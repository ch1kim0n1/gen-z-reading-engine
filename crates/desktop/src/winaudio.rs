//! What `say` and `afconvert` do on a Mac, with the parts Windows has for it:
//! its own voices, and Media Foundation for sound files. All of it runs on this
//! computer.

use std::path::Path;
use std::time::{Duration, Instant};

use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{GUID, HSTRING, Result as WinResult};

/// `AsyncStatus::Started`, whose own type this crate does not name.
const STARTED: i32 = 0;
/// The encoder takes 44.1 or 48 kHz only.
const AAC_RATE: u32 = 44_100;
/// 96 kbit/s, the lowest the encoder of Windows offers. A Mac uses 48.
const AAC_BYTES_PER_SECOND: u32 = 12_000;
const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;

/// COM on this thread, for as long as this lives.
struct Com(bool);

impl Com {
    fn new() -> Self {
        // SAFETY: no arguments to keep alive; `drop` balances a success. An
        // error means the thread has COM in another mode, which works too.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful call in `new`, on the same thread.
            unsafe { CoUninitialize() }
        }
    }
}

/// Media Foundation, started once for each use.
struct Media(#[allow(dead_code)] Com);

impl Media {
    fn new() -> WinResult<Self> {
        let com = Com::new();
        // SAFETY: plain values; `drop` balances it.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE)? };
        Ok(Self(com))
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        // SAFETY: balances the successful call in `new`.
        let _ = unsafe { MFShutdown() };
    }
}

fn said(e: windows::core::Error) -> String {
    e.message()
}

/// The names of the installed voices.
pub(crate) fn voices() -> Result<Vec<String>, String> {
    let _com = Com::new();
    let work = || -> WinResult<Vec<String>> {
        SpeechSynthesizer::AllVoices()?
            .into_iter()
            .map(|v| Ok(v.DisplayName()?.to_string()))
            .collect()
    };
    work().map_err(said)
}

/// `text` as a WAV file. `None` reads with the voice picked in Windows, and
/// the answer is `None` when the voice took longer than `limit`.
pub(crate) fn read(
    voice: Option<&str>,
    text: &str,
    limit: Duration,
) -> Result<Option<Vec<u8>>, String> {
    let _com = Com::new();
    let work = || -> WinResult<Option<Vec<u8>>> {
        let reader = SpeechSynthesizer::new()?;
        if let Some(name) = voice {
            for v in SpeechSynthesizer::AllVoices()? {
                if v.DisplayName()?.to_string_lossy() == name {
                    reader.SetVoice(&v)?;
                    break;
                }
            }
        }
        // Plain text, not SSML: a book can't give the voice commands.
        let task = reader.SynthesizeTextToStreamAsync(&HSTRING::from(text))?;
        let started = Instant::now();
        while task.Status()?.0 == STARTED {
            if started.elapsed() > limit {
                let _ = task.Cancel();
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let stream = task.GetResults()?;
        let size = u32::try_from(stream.Size()?).map_err(|_| E_FAIL)?;
        let data = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let got = data.LoadAsync(size)?.get()?;
        let mut wav = vec![0; got as usize];
        data.ReadBytes(&mut wav)?;
        Ok(Some(wav))
    };
    work().map_err(said)
}

/// 16-bit mono sound, or AAC of it, at `rate`.
fn kind(format: &GUID, rate: u32, bytes_per_second: u32) -> WinResult<IMFMediaType> {
    // SAFETY: calls on an object this function owns, with keys and values that
    // live through each call.
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, format)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)?;
        t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_second)?;
        if *format == MFAudioFormat_PCM {
            t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2)?;
            t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
        }
        Ok(t)
    }
}

/// Hands the sound in a file on as 16-bit mono pieces at `rate`.
/// Call with `Media` alive.
fn each_piece(
    from: &Path,
    rate: u32,
    mut take: impl FnMut(&[u8]) -> WinResult<()>,
) -> WinResult<()> {
    // SAFETY: every pointer handed over is to a local that outlives its call,
    // and the slice is used only between Lock and Unlock.
    unsafe {
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(from), None)?;
        reader.SetStreamSelection(ALL, false)?;
        reader.SetStreamSelection(AUDIO, true)?;
        reader.SetCurrentMediaType(AUDIO, None, &kind(&MFAudioFormat_PCM, rate, rate * 2)?)?;
        loop {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(AUDIO, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut at, mut size) = (std::ptr::null_mut(), 0);
                buffer.Lock(&mut at, None, Some(&mut size))?;
                let taken = if at.is_null() || size == 0 {
                    Ok(())
                } else {
                    take(std::slice::from_raw_parts(at, size as usize))
                };
                buffer.Unlock()?;
                taken?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(());
            }
        }
    }
}

/// The sound of a WAV or AAC file, 16-bit mono at `rate`, without a header.
pub(crate) fn sound(from: &Path, rate: u32) -> Result<Vec<u8>, String> {
    let work = || -> WinResult<Vec<u8>> {
        let _media = Media::new()?;
        let mut all = Vec::new();
        each_piece(from, rate, |piece| {
            all.extend_from_slice(piece);
            Ok(())
        })?;
        Ok(all)
    };
    work().map_err(said)
}

/// A WAV file as AAC in an MPEG-4 file.
pub(crate) fn to_aac(from: &Path, to: &Path) -> Result<(), String> {
    let work = || -> WinResult<()> {
        let _media = Media::new()?;
        // SAFETY: as in `each_piece`; the copy fills a buffer made for its size.
        unsafe {
            let mut options = None;
            MFCreateAttributes(&mut options, 1)?;
            let options = options.ok_or(E_FAIL)?;
            options.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(to), None, &options)?;
            let stream =
                writer.AddStream(&kind(&MFAudioFormat_AAC, AAC_RATE, AAC_BYTES_PER_SECOND)?)?;
            let plain = kind(&MFAudioFormat_PCM, AAC_RATE, AAC_RATE * 2)?;
            writer.SetInputMediaType(stream, &plain, None)?;
            writer.BeginWriting()?;
            // Times are in units of 100 ns.
            let time = |bytes: u64| (bytes / 2 * 10_000_000 / u64::from(AAC_RATE)) as i64;
            let mut done = 0u64;
            each_piece(from, AAC_RATE, |piece| {
                let size = piece.len() as u32;
                let buffer = MFCreateMemoryBuffer(size)?;
                let mut at = std::ptr::null_mut();
                buffer.Lock(&mut at, None, None)?;
                std::ptr::copy_nonoverlapping(piece.as_ptr(), at, piece.len());
                buffer.Unlock()?;
                buffer.SetCurrentLength(size)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                let start = time(done);
                done += u64::from(size);
                sample.SetSampleTime(start)?;
                sample.SetSampleDuration(time(done) - start)?;
                writer.WriteSample(stream, &sample)
            })?;
            writer.Finalize()
        }
    };
    work().map_err(said)
}

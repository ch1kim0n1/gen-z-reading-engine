//! Local WebAssembly text plugins. No host imports or persistent execution.
use crate::{CmdResult, Shared, err};
use gzre_storage::Storage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use wasmi::{Config, Engine, ExternType, Linker, Module, Store, StoreLimitsBuilder, ValType};

pub(crate) const KEY: &str = "plugins.v1";
const SIZE: usize = 64 * 1024;
const TEXT: usize = 8192;
const ENTRY: &str = "gzre_text_v1";
const BAD: &str = "Choose a valid version 1 text plugin with no imports.";
const STOP: &str = "The plugin stopped or exceeded its limits.";

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Info {
    id: String,
    name: String,
    enabled: bool,
}
#[derive(Serialize, Deserialize)]
struct Plugin {
    info: Info,
    bytes: Vec<u8>,
}

fn compile(bytes: &[u8]) -> CmdResult<Module> {
    if bytes.len() > SIZE {
        return Err("Plugins can be up to 64 KiB.".into());
    }
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, bytes).map_err(|_| BAD)?;
    if module.imports().next().is_some()
        || !matches!(module.get_export("memory"), Some(ExternType::Memory(_)))
        || !matches!(module.get_export(ENTRY),Some(ExternType::Func(f)) if f.params()==[ValType::I32] && f.results()==[ValType::I32])
    {
        return Err(BAD.into());
    }
    Ok(module)
}

fn execute(plugin: &Plugin, allow: bool, text: &str) -> CmdResult<String> {
    if !plugin.info.enabled || !allow {
        return Err("Allow this plugin to read the supplied text for this run.".into());
    }
    if text.len() > TEXT || plugin.info.id != hex::encode(Sha256::digest(&plugin.bytes)) {
        return Err("Check plugin identity and the 8 KiB input limit.".into());
    }
    let module = compile(&plugin.bytes)?;
    let engine = module.engine();
    let limits = StoreLimitsBuilder::new()
        .instances(1)
        .memories(1)
        .memory_size(SIZE)
        .tables(0)
        .table_elements(0)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(engine, limits);
    store.limiter(|s| s);
    store.set_fuel(500_000).map_err(|_| STOP)?;
    let instance = Linker::new(engine)
        .instantiate_and_start(&mut store, &module)
        .map_err(|_| STOP)?;
    let memory = instance.get_memory(&store, "memory").ok_or(BAD)?;
    memory
        .write(&mut store, 0, text.as_bytes())
        .map_err(|_| STOP)?;
    let run = instance
        .get_typed_func::<i32, i32>(&store, ENTRY)
        .map_err(|_| BAD)?;
    let len = run.call(&mut store, text.len() as i32).map_err(|_| STOP)?;
    if !(0..=TEXT as i32).contains(&len) {
        return Err(STOP.into());
    }
    let mut output = vec![0; len as usize];
    memory.read(&store, 0, &mut output).map_err(|_| STOP)?;
    String::from_utf8(output).map_err(|_| "The plugin returned invalid text.".into())
}

fn load(db: &Storage) -> CmdResult<Vec<Plugin>> {
    Ok(db.setting(KEY).map_err(err)?.unwrap_or_default())
}
fn list(all: Vec<Plugin>) -> Vec<Info> {
    all.into_iter().map(|p| p.info).collect()
}

fn install(db: &mut Storage, name: String, bytes: Vec<u8>) -> CmdResult<Vec<Info>> {
    compile(&bytes)?;
    let mut all = load(db)?;
    let id = hex::encode(Sha256::digest(&bytes));
    if all.iter().any(|p| p.info.id == id) {
        return Err("Already installed.".into());
    }
    if all.len() >= 8 {
        return Err("Remove a plugin before adding a ninth.".into());
    }
    all.push(Plugin {
        info: Info {
            id,
            name,
            enabled: false,
        },
        bytes,
    });
    db.set_setting(KEY, &all).map_err(err)?;
    Ok(list(all))
}

#[tauri::command]
pub(crate) fn installed_plugins(state: State<'_, Shared>) -> CmdResult<Vec<Info>> {
    load(&*state.storage()?).map(list)
}

#[tauri::command]
pub(crate) async fn install_plugin(
    app: AppHandle,
    state: State<'_, Shared>,
) -> CmdResult<Vec<Info>> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(picked) = app
            .dialog()
            .file()
            .add_filter("WebAssembly", &["wasm"])
            .blocking_pick_file()
        else {
            return load(&*state.storage()?).map(list);
        };
        let path = picked.into_path().map_err(err)?;
        if !path.symlink_metadata().map_err(err)?.is_file() {
            return Err(BAD.into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .map_err(err)?
            .take(SIZE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(err)?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Plugin")
            .chars()
            .take(64)
            .collect();
        install(&mut *state.storage()?, name, bytes)
    })
    .await
    .map_err(err)?
}

fn change(db: &mut Storage, id: &str, enabled: Option<bool>) -> CmdResult<Vec<Info>> {
    let mut all = load(db)?;
    let i = all
        .iter()
        .position(|p| p.info.id == id)
        .ok_or("Plugin no longer installed.")?;
    if let Some(on) = enabled {
        all[i].info.enabled = on
    } else {
        all.remove(i);
    }
    db.set_setting(KEY, &all).map_err(err)?;
    Ok(list(all))
}
#[tauri::command]
pub(crate) fn change_plugin(
    state: State<'_, Shared>,
    id: String,
    enabled: Option<bool>,
) -> CmdResult<Vec<Info>> {
    change(&mut *state.storage()?, &id, enabled)
}

#[tauri::command]
pub(crate) async fn run_plugin(
    state: State<'_, Shared>,
    id: String,
    allow: bool,
    text: String,
) -> CmdResult<String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = state.storage()?;
        let plugin = load(&db)?
            .into_iter()
            .find(|p| p.info.id == id)
            .ok_or("Plugin no longer installed.")?;
        execute(&plugin, allow, &text)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capability_grant_is_required_each_time() {
        let path = std::env::temp_dir().join(gzre_domain::RecordId::new().to_string());
        let mut db = Storage::open(&path, &gzre_storage::StorageKey::generate()).unwrap();
        let wasm = wat::parse_str(include_str!("../../../examples/plugins/uppercase.wat")).unwrap();
        let info = install(&mut db, "Uppercase".into(), wasm)
            .unwrap()
            .remove(0);
        let run = |db: &Storage, allow| execute(&load(db).unwrap()[0], allow, "abc é");
        assert!(run(&db, true).is_err());
        change(&mut db, &info.id, Some(true)).unwrap();
        assert!(run(&db, false).is_err());
        assert_eq!(run(&db, true).unwrap(), "ABC é");
        assert!(execute(&load(&db).unwrap()[0], true, &"x".repeat(TEXT + 1)).is_err());
        change(&mut db, &info.id, Some(false)).unwrap();
        assert!(run(&db, true).is_err());
        change(&mut db, &info.id, None).unwrap();
        assert!(load(&db).unwrap().is_empty());
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn no_imports_and_bounded_execution() {
        assert!(compile(b"invalid").is_err());
        for name in ["filesystem", "network", "secrets"] {
            let bytes=wat::parse_str(format!(r#"(module (import "host" "{name}" (func)) (memory (export "memory") 1) (func (export "gzre_text_v1") (param i32) (result i32) i32.const 0))"#)).unwrap();
            assert!(compile(&bytes).is_err());
        }
        for body in [
            "(loop br 0) i32.const 0",
            "i32.const 9000",
            "i32.const 1 memory.grow",
            "i32.const 0 i32.const 255 i32.store8 i32.const 1",
        ] {
            let bytes=wat::parse_str(format!(r#"(module (memory (export "memory") 1) (func (export "gzre_text_v1") (param i32) (result i32) {body}))"#)).unwrap();
            let info = Info {
                id: hex::encode(Sha256::digest(&bytes)),
                name: "test".into(),
                enabled: true,
            };
            assert!(execute(&Plugin { info, bytes }, true, "").is_err());
        }
    }
}

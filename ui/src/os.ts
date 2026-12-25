// The words that differ between the two systems the app runs on.
export const WINDOWS = /Windows/.test(navigator.userAgent);
export const COMPUTER = WINDOWS ? "PC" : "Mac";
export const OS = WINDOWS ? "Windows" : "macOS";
/** What keeps older copies of the disk, and what encrypts all of it. */
export const DISK_COPIES = WINDOWS ? "File History" : "Time Machine";
export const DISK_LOCK = WINDOWS ? "BitLocker or device encryption" : "FileVault";
/** Where the system keeps the app's keys. */
export const KEYCHAIN = WINDOWS ? "Credential Manager" : "keychain";
export const SYSTEM_KEYCHAIN = WINDOWS ? "Windows Credential Manager" : "system keychain";

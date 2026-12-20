use dioxus::prelude::*;

use crate::bridge::{Api, AppState, BackupState, SettingsState, Theme};
use crate::views::use_ui;
use crate::views::widgets::{
    Btn, Card, Chip, Divider, ErrorBanner, Field, Icon, InfoBanner, Modal, PageHeader,
    SectionTitle, Toggle,
};

#[component]
pub fn DriveRestoreDialog() -> Element {
    let ui = use_ui();
    let b = ui.global::<BackupState>().read().clone();
    let api = ui.global::<Api>();
    let (a1, a2) = (api.clone(), api.clone());
    rsx! {
        Modal {
            title: "Restore from Google Drive",
            sub: "Backups in the “OpenBill Backups” folder, newest first. Restoring replaces all current data.",
            onclose: move |_| a1.invoke_drive_list_close(),
            if b.drive_list_loading {
                div { class: "text-muted", "Loading your backups…" }
            } else if b.drive_backups.is_empty() {
                div { class: "text-muted", "There are no backups on Google Drive yet." }
            }
            if !b.drive_backups.is_empty() {
                div { class: "ob-scroll flex max-h-[360px] flex-col",
                    for (i, f) in b.drive_backups.iter().enumerate() {
                        {
                            let api = api.clone();
                            rsx! {
                                button {
                                    key: "{i}",
                                    r#type: "button",
                                    class: "flex h-[58px] shrink-0 items-center gap-3 rounded-sm px-2.5 text-left hover:bg-primary-soft active:bg-primary-soft-2",
                                    onclick: move |_| api.invoke_drive_restore_pick(i as i32),
                                    span { class: "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-primary-soft text-link",
                                        Icon { name: "backup", size: 18 }
                                    }
                                    span { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                                        span { class: "truncate font-semibold", "{f.name}" }
                                        span { class: "text-xs text-muted", "{f.detail}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "flex justify-end",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a2.invoke_drive_list_close() }
            }
        }
    }
}

#[component]
pub fn UnlockBackupDialog() -> Element {
    let ui = use_ui();
    let b = ui.global::<BackupState>().read().clone();
    let st = ui.global::<BackupState>();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    rsx! {
        Modal {
            title: "Enter the backup password",
            sub: b.unlock_info.clone(),
            width: 460,
            onclose: move |_| a1.invoke_backup_unlock_cancel(),
            ErrorBanner { text: b.unlock_error.clone() }
            Field {
                label: "Backup password",
                input_type: "password",
                autofocus: true,
                value: b.unlock_password.clone(),
                oninput: move |t| st.set_unlock_password(t),
                onaccept: move |_| a2.invoke_backup_unlock(),
            }
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a3.invoke_backup_unlock_cancel() }
                Btn {
                    text: if b.unlock_working { "Checking…" } else { "Continue" },
                    icon: "lock",
                    enabled: !b.unlock_working,
                    onclick: move |_| a4.invoke_backup_unlock(),
                }
            }
        }
    }
}

#[component]
fn SettingRow(icon: &'static str, title: String, body: String, children: Element) -> Element {
    rsx! {
        div { class: "flex items-center gap-3.5",
            span { class: "flex h-10 w-10 shrink-0 items-center justify-center self-start rounded-full bg-primary-soft text-link",
                Icon { name: icon, size: 20 }
            }
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                div { class: "font-bold", "{title}" }
                div { class: "text-sm break-words text-muted", "{body}" }
            }
            {children}
        }
    }
}

const FREQUENCIES: [(&str, &str); 6] = [
    ("off", "Off"),
    ("hourly", "Hourly"),
    ("6h", "Every 6 hours"),
    ("daily", "Daily"),
    ("weekly", "Weekly"),
    ("monthly", "Monthly"),
];

const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];

#[component]
pub fn SettingsPage() -> Element {
    let ui = use_ui();
    let app = ui.global::<AppState>().read().clone();
    let s = ui.global::<SettingsState>().read().clone();
    let b = ui.global::<BackupState>().read().clone();
    let theme = ui.global::<Theme>().get_mode();
    rsx! {
        div { class: "ob-scroll h-full",
            div { class: "mx-auto flex max-w-[860px] flex-col gap-[18px] p-4 wide:p-6",
                PageHeader { title: "Backup & settings", sub: "Protect your data and manage security." }
                BackupCard { app: app.clone(), s: s.clone(), b: b.clone() }
                PasswordCard { b: b.clone() }
                ScheduleCard { b: b.clone() }
                DriveCard { b: b.clone(), mobile: app.mobile }
                Card {
                    SectionTitle { text: "Appearance", sub: "System follows your device's light or dark setting." }
                    div { class: "flex flex-wrap gap-2", role: "radiogroup",
                        for (key, label) in THEMES {
                            {
                                let api = ui.global::<Api>();
                                rsx! {
                                    Chip { key: "{key}", text: label, active: theme == key, onclick: move |_| api.invoke_set_theme(key.to_string()) }
                                }
                            }
                        }
                    }
                }
                if s.biometric_supported {
                    BiometricCard { s: s.clone() }
                }
                PinCard { s: s.clone() }
                RecoveryKeyCard { s: s.clone() }
                DataCard { s, mobile: app.mobile }
            }
        }
    }
}

#[component]
fn BackupCard(app: AppState, s: SettingsState, b: BackupState) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2) = (api.clone(), api.clone());
    rsx! {
        Card {
            SectionTitle { text: "Backup & restore", sub: format!("Last backup: {}", s.last_backup) }
            SettingRow {
                icon: "download",
                title: "Create a backup",
                body: "Saves everything — customers, orders, invoices with all versions, items and stock, templates and settings — into a single .obbackup file.",
                Btn { text: "Back up now", wide_text: true, icon: "download", onclick: move |_| a1.invoke_create_backup() }
            }
            Divider {}
            SettingRow {
                icon: "upload",
                title: "Restore from backup",
                body: "Replaces all current data with the backup's contents. You'll sign in again with the PIN that was active when the backup was made.",
                Btn { text: "Restore…", wide_text: true, icon: "upload", kind: "secondary", onclick: move |_| a2.invoke_restore_backup() }
            }
            if b.has_password {
                InfoBanner { text: "Backups are encrypted with your backup password." }
            } else {
                InfoBanner {
                    tone: "warn",
                    text: "Backups aren't encrypted yet: anyone with the file can read it. Set a backup password below to encrypt every backup.",
                }
            }
            if app.mobile {
                InfoBanner { text: "Backups, invoices and exports are saved in the OpenBill folder below. To restore or import, copy the file into that folder first." }
                div { class: "text-xs break-all text-muted", "{app.export_folder}" }
            }
        }
    }
}

#[component]
fn PasswordCard(b: BackupState) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let st = ui.global::<BackupState>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    let (st1, st2) = (st.clone(), st.clone());
    let sub = if b.has_password {
        b.password_info.clone()
    } else {
        "Encrypts every backup, so only someone with this password can open it. Needed for Google Drive.".to_string()
    };
    let edit_kind: &'static str = if b.has_password {
        "secondary"
    } else {
        "primary"
    };
    rsx! {
        Card {
            SectionTitle { text: "Backup password", sub }
            ErrorBanner { text: b.password_error.clone() }
            if !b.password_editing {
                div {
                    Btn {
                        text: if b.has_password { "Change password" } else { "Set backup password" },
                        icon: "key",
                        kind: edit_kind,
                        onclick: move |_| a1.invoke_backup_password_edit(true),
                    }
                }
            } else {
                div { class: "flex flex-col gap-3 wide:flex-row",
                    Field {
                        label: "Backup password",
                        input_type: "password",
                        value: b.new_password.clone(),
                        oninput: move |t| st1.set_new_password(t),
                    }
                    Field {
                        label: "Confirm password",
                        input_type: "password",
                        value: b.confirm_password.clone(),
                        oninput: move |t| st2.set_confirm_password(t),
                        onaccept: move |_| a2.invoke_backup_password_save(),
                    }
                }
                InfoBanner {
                    tone: "warn",
                    text: "Write this password down and keep it safe. If it's lost, encrypted backups can't be opened by you or anyone else. Backups made before a change still need the password they were made with.",
                }
                div { class: "flex justify-end gap-2",
                    Btn { text: "Cancel", kind: "secondary", onclick: move |_| a3.invoke_backup_password_edit(false) }
                    Btn {
                        text: if b.password_saving { "Saving…" } else { "Save password" },
                        icon: "lock",
                        enabled: !b.password_saving,
                        onclick: move |_| a4.invoke_backup_password_save(),
                    }
                }
            }
        }
    }
}

#[component]
fn ScheduleCard(b: BackupState) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    let folder_body = if b.folder.is_empty() {
        "Choose a folder. A folder synced by OneDrive, Dropbox or Google Drive for desktop works too.".to_string()
    } else {
        b.folder.clone()
    };
    let drive_body = if !b.drive_connected {
        "Connect Google Drive below first.".to_string()
    } else if !b.has_password {
        "Set a backup password first: only encrypted backups are uploaded.".to_string()
    } else {
        format!(
            "Encrypted backups go to the “OpenBill Backups” folder in {}.",
            b.drive_account
        )
    };
    let folder_color = if b.folder_failed {
        "text-danger-fg"
    } else {
        "text-muted"
    };
    let drive_color = if b.drive_failed {
        "text-danger-fg"
    } else {
        "text-muted"
    };
    rsx! {
        Card {
            SectionTitle {
                text: "Automatic backups",
                sub: "Run while OpenBill is open. If one was missed, it runs the next time you open the app. Nothing is saved when nothing changed.",
            }
            div { class: "flex flex-wrap gap-2", role: "radiogroup",
                for (key, label) in FREQUENCIES {
                    {
                        let api = api.clone();
                        rsx! {
                            Chip { key: "{key}", text: label, active: b.frequency == key, onclick: move |_| api.invoke_schedule_frequency(key.to_string()) }
                        }
                    }
                }
            }
            if b.frequency != "off" {
                div { class: "flex flex-col gap-3.5",
                    SettingRow { icon: "folder", title: "Save to a folder", body: folder_body,
                        Toggle {
                            checked: b.to_folder,
                            label: "Save automatic backups to a folder",
                            ontoggle: move |on| a1.invoke_schedule_to_folder(on),
                        }
                    }
                    div { class: "flex items-center gap-2.5 wide:pl-[54px]",
                        Btn { text: "Choose folder…", icon: "folder", kind: "secondary", small: true, onclick: move |_| a2.invoke_schedule_choose_folder() }
                        span { class: "min-w-0 flex-1 text-sm {folder_color}", "{b.folder_status}" }
                    }
                    Divider {}
                    SettingRow { icon: "upload", title: "Upload to Google Drive", body: drive_body,
                        Toggle {
                            checked: b.to_drive,
                            enabled: (b.drive_connected && b.has_password) || b.to_drive,
                            label: "Upload automatic backups to Google Drive",
                            ontoggle: move |on| a3.invoke_schedule_to_drive(on),
                        }
                    }
                    if !b.drive_status.is_empty() {
                        div { class: "text-sm wide:pl-[54px] {drive_color}", "{b.drive_status}" }
                    }
                    Divider {}
                    div { class: "flex flex-wrap items-center gap-2",
                        span { "Keep the latest" }
                        for n in [5, 10, 30, 90] {
                            {
                                let api = api.clone();
                                rsx! {
                                    Chip { key: "{n}", text: "{n}", active: b.keep == n, onclick: move |_| api.invoke_schedule_keep(n) }
                                }
                            }
                        }
                        span { class: "flex-1" }
                        Btn { text: "Back up now", icon: "refresh", kind: "secondary", enabled: !b.busy, onclick: move |_| a4.invoke_schedule_run_now() }
                    }
                }
            }
            if b.busy {
                InfoBanner { text: b.busy_text.clone() }
            }
        }
    }
}

#[component]
fn DriveCard(b: BackupState, mobile: bool) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4, a5) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    rsx! {
        Card {
            SectionTitle { text: "Google Drive", sub: "Keep encrypted backups in your own Google Drive." }
            if !b.drive_available {
                InfoBanner { text: b.drive_unavailable_reason.clone() }
            }
            if b.drive_available && !b.drive_connected && !b.connecting {
                div { class: "text-muted",
                    "OpenBill only gets access to the files it creates; it can't see anything else in your Drive. Backups are encrypted on this device before they're uploaded, and they go straight to Google, with no OpenBill server in between."
                }
                div {
                    Btn { text: "Connect Google Drive", icon: "open", onclick: move |_| a1.invoke_drive_connect() }
                }
            }
            if b.connecting {
                div { class: "flex items-center gap-3",
                    span { class: "flex-1 text-muted",
                        if mobile { "Finish signing in to Google…" } else { "Finish signing in to Google in your browser, then come back here." }
                    }
                    Btn { text: "Cancel", kind: "secondary", onclick: move |_| a2.invoke_drive_cancel_connect() }
                }
            }
            if b.drive_connected {
                SettingRow { icon: "shield", title: "Connected", body: b.drive_account.clone() }
                div { class: "flex flex-col gap-2 wide:flex-row",
                    Btn { text: "Back up to Drive now", icon: "upload", enabled: !b.busy, onclick: move |_| a3.invoke_drive_backup_now() }
                    Btn { text: "Restore from Drive…", icon: "download", kind: "secondary", enabled: !b.busy, onclick: move |_| a4.invoke_drive_restore() }
                    Btn { text: "Disconnect", icon: "close", kind: "ghost", enabled: !b.busy, onclick: move |_| a5.invoke_drive_disconnect() }
                }
            }
        }
    }
}

#[component]
fn BiometricCard(s: SettingsState) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let body = if s.biometric_available {
        "Open OpenBill with your fingerprint or face. Your PIN always works too."
    } else {
        "Set up a fingerprint or face in your phone's settings to use this."
    };
    rsx! {
        Card {
            SettingRow { icon: "fingerprint", title: "Biometric unlock", body,
                Toggle {
                    enabled: s.biometric_available || s.biometric_enabled,
                    checked: s.biometric_enabled,
                    label: "Biometric unlock",
                    ontoggle: move |on| api.invoke_set_biometric(on),
                }
            }
        }
    }
}

#[component]
fn PinCard(s: SettingsState) -> Element {
    let ui = use_ui();
    let st = ui.global::<SettingsState>();
    let api = ui.global::<Api>();
    let (st1, st2, st3) = (st.clone(), st.clone(), st.clone());
    let (a1, a2) = (api.clone(), api.clone());
    rsx! {
        Card {
            SectionTitle { text: "Change PIN" }
            ErrorBanner { text: s.pin_error.clone() }
            div { class: "flex flex-col gap-3 wide:flex-row",
                Field { label: "Current PIN", input_type: "password", value: s.current_pin.clone(), oninput: move |t| st1.set_current_pin(t) }
                Field { label: "New PIN", input_type: "password", value: s.new_pin.clone(), oninput: move |t| st2.set_new_pin(t) }
                Field {
                    label: "Confirm new PIN",
                    input_type: "password",
                    value: s.confirm_pin.clone(),
                    oninput: move |t| st3.set_confirm_pin(t),
                    onaccept: move |_| a1.invoke_change_pin(),
                }
            }
            div { class: "flex justify-end",
                Btn { text: "Update PIN", icon: "lock", onclick: move |_| a2.invoke_change_pin() }
            }
        }
    }
}

#[component]
fn RecoveryKeyCard(s: SettingsState) -> Element {
    let ui = use_ui();
    let st = ui.global::<SettingsState>();
    let api = ui.global::<Api>();
    let (st1, st2) = (st.clone(), st.clone());
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let key = s.new_key.clone();
    rsx! {
        Card {
            SectionTitle {
                text: "Recovery key",
                sub: "Lost your recovery key? Issue a new one. The old key stops working immediately.",
            }
            ErrorBanner { text: s.key_error.clone() }
            if s.new_key.is_empty() {
                div { class: "flex items-end gap-3",
                    Field {
                        label: "Enter your PIN to continue",
                        input_type: "password",
                        value: s.key_pin.clone(),
                        oninput: move |t| st1.set_key_pin(t),
                        onaccept: move |_| a1.invoke_regenerate_key(),
                    }
                    Btn { text: "New recovery key", wide_text: true, icon: "key", kind: "secondary", onclick: move |_| a2.invoke_regenerate_key() }
                }
            } else {
                div { class: "flex flex-col gap-3",
                    div { class: "flex min-h-16 items-center justify-center rounded-md border border-glass-edge bg-glass-soft p-3 text-center font-mono text-[15px] font-bold tracking-[1px] break-all select-text wide:text-[20px]",
                        "{s.new_key}"
                    }
                    InfoBanner { tone: "warn", text: "Save this key now. It won't be shown again." }
                    div { class: "flex justify-end gap-2",
                        Btn { text: "Copy", icon: "copy", kind: "secondary", onclick: move |_| a3.invoke_copy_text(key.clone()) }
                        Btn { text: "I've saved it", icon: "check", onclick: move |_| st2.set_new_key(String::new()) }
                    }
                }
            }
        }
    }
}

#[component]
fn DataCard(s: SettingsState, mobile: bool) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    rsx! {
        Card {
            SectionTitle { text: "Data on this device" }
            div { class: "text-muted", "{s.stats}" }
            div { class: "flex items-center gap-2.5",
                div { class: "flex h-[38px] min-w-0 flex-1 items-center rounded-full border border-glass-edge bg-glass-soft px-4 text-sm text-muted",
                    span { class: "truncate select-text", "{s.data_dir}" }
                }
                if !mobile {
                    Btn { text: "Open folder", wide_text: true, icon: "open", kind: "secondary", onclick: move |_| api.invoke_open_data_dir() }
                }
            }
        }
    }
}

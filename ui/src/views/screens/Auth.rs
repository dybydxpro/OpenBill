use dioxus::prelude::*;

use crate::bridge::{Api, AuthState, MainWindow};
use crate::views::widgets::{Btn, ErrorBanner, Icon, InfoBanner};
use crate::views::{APP_ICON, use_ui};

const FEATURES: [&str; 4] = [
    "Create orders and professional PDF invoices",
    "Keep every invoice revision",
    "Track sales, payments and overdue bills",
    "Back up and restore in one click",
];

fn title(mode: &str) -> &'static str {
    match mode {
        "setup-pin" => "Create your PIN",
        "setup-confirm" => "Confirm your PIN",
        "setup-key" => "Save your recovery key",
        "reset-key" => "Reset your PIN",
        "reset-pin" => "Choose a new PIN",
        "reset-confirm" => "Confirm your new PIN",
        "reset-done" => "PIN changed",
        "setup-biometric" => "Unlock with biometrics?",
        _ => "Welcome back",
    }
}

fn subtitle(mode: &str, biometric_ready: bool) -> &'static str {
    match mode {
        "setup-pin" => {
            "Choose a 6-digit PIN. You'll enter it each time you open OpenBill on this device."
        }
        "setup-confirm" | "reset-confirm" => "Enter the same 6 digits again.",
        "setup-key" => "If you ever forget your PIN, this key lets you set a new one.",
        "reset-key" => "Enter the recovery key you saved when you set up OpenBill.",
        "reset-pin" => "Recovery key accepted. Pick a new 6-digit PIN.",
        "reset-done" => "Your old recovery key no longer works. Save this new one.",
        "setup-biometric" => {
            "Open OpenBill with your fingerprint or face. Your PIN keeps working, and you can change this later in Settings."
        }
        _ if biometric_ready => "Use your fingerprint or face, or enter your PIN.",
        _ => "Enter your PIN to unlock your business data.",
    }
}

#[component]
pub fn AuthScreen() -> Element {
    let ui = use_ui();
    let s = ui.global::<AuthState>().read().clone();
    let mode = s.mode.as_str();
    let pin_mode = matches!(
        mode,
        "setup-pin" | "setup-confirm" | "login" | "reset-pin" | "reset-confirm"
    );
    let badge = match mode {
        "setup-biometric" => "fingerprint",
        "setup-key" | "reset-done" | "reset-key" => "key",
        _ => "shield",
    };
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4, a5, a6) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    rsx! {
        div { class: "flex h-full",

            div { class: "hidden w-[42%] flex-col justify-center gap-[18px] py-14 pr-6 pl-14 min-[900px]:flex",
                div { class: "flex items-center gap-3",
                    img { class: "h-[46px] w-[46px]", src: APP_ICON, alt: "" }
                    div { class: "text-[24px] font-bold", "OpenBill" }
                }
                div { class: "text-[34px] leading-tight font-bold", "Orders, invoices and reports for growing businesses." }
                div { class: "text-lg text-muted", "Everything stays on this device, protected by your PIN." }
                div { class: "flex flex-col gap-2.5 pt-3",
                    for feature in FEATURES {
                        div { class: "flex items-center gap-2.5",
                            span { class: "flex h-6 w-6 items-center justify-center rounded-full border border-glass-edge bg-glass-strong text-link",
                                Icon { name: "check", size: 14 }
                            }
                            span { class: "text-base", "{feature}" }
                        }
                    }
                }
            }

            div { class: "ob-scroll flex flex-1 py-6",
                div { class: "glass m-auto flex w-[min(100%-32px,440px)] flex-col gap-5 rounded-[30px] p-[22px] wide:p-8",
                    div { class: "flex flex-col items-center gap-2.5 text-center",
                        span { class: "flex h-14 w-14 items-center justify-center rounded-full bg-primary-soft text-link",
                            Icon { name: badge, size: 28 }
                        }
                        h1 { class: "m-0 text-[calc(var(--ob-fs-xl)+2px)] font-bold", "{title(mode)}" }
                        div { class: "text-base text-muted", "{subtitle(mode, s.biometric_ready)}" }
                    }
                    ErrorBanner { text: s.error.clone() }
                    if pin_mode {
                        PinPad {}
                    }
                    if mode == "login" && s.biometric_ready {
                        Btn {
                            text: "Use fingerprint or face",
                            icon: "fingerprint",
                            kind: "secondary",
                            enabled: !s.busy && !s.biometric_busy,
                            onclick: move |_| a1.invoke_biometric_unlock(),
                        }
                    }
                    if mode == "setup-biometric" {
                        div { class: "flex flex-col gap-2.5",
                            Btn {
                                text: "Turn on biometric unlock",
                                icon: "fingerprint",
                                enabled: !s.biometric_busy,
                                onclick: move |_| a2.invoke_biometric_enable(),
                            }
                            Btn {
                                text: "Not now",
                                kind: "ghost",
                                enabled: !s.biometric_busy,
                                onclick: move |_| a3.invoke_biometric_skip(),
                            }
                        }
                    }
                    if s.busy {
                        div { class: "flex items-center justify-center gap-2 text-muted",
                            Icon { name: "refresh", size: 18, class: "ob-spin" }
                            "Checking…"
                        }
                    }
                    if mode == "setup-key" || mode == "reset-done" {
                        RecoveryKeyView {}
                    }
                    if mode == "reset-key" {
                        RecoveryKeyInput {}
                    }
                    div { class: "flex justify-center",
                        if mode == "login" {
                            LinkText { text: "Forgot your PIN?", onclick: move |_| a4.invoke_auth_forgot() }
                        }
                        if mode == "setup-confirm" || mode == "reset-confirm" {
                            LinkText { text: "Start over", onclick: move |_| a5.invoke_auth_back() }
                        }
                        if mode == "reset-key" || mode == "reset-pin" {
                            LinkText { text: "Back to sign in", onclick: move |_| a6.invoke_auth_back() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LinkText(text: &'static str, onclick: EventHandler<()>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "py-1 text-base font-semibold text-link hover:text-link-hover",
            onclick: move |_| onclick.call(()),
            "{text}"
        }
    }
}

fn pin_key(ui: &MainWindow, key: &str) {
    ui.global::<Api>().invoke_pin_key(key.to_string());
}

#[component]
fn PinPad() -> Element {
    let ui = use_ui();
    let s = ui.global::<AuthState>().read().clone();
    let mut pad = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let refocus = move || {
        if let Some(el) = pad() {
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    };
    let keys_ui = ui.clone();
    let show_ui = ui.clone();
    let press_ui = ui.clone();
    let press = EventHandler::new(move |k: &'static str| {
        pin_key(&press_ui, if k.is_empty() { "back" } else { k });
        refocus();
    });
    let eye: &'static str = if s.show_pin { "eye-off" } else { "eye" };
    let digits = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
    rsx! {
        div {
            class: "flex flex-col gap-[18px] outline-none",
            tabindex: "0",
            onmounted: move |e| {
                let el = e.data();
                pad.set(Some(el.clone()));
                spawn(async move {
                    let _ = el.set_focus(true).await;
                });
            },
            onkeydown: move |e| match e.key() {
                Key::Backspace => pin_key(&keys_ui, "back"),
                Key::Escape => pin_key(&keys_ui, "clear"),
                Key::Enter => {}
                Key::Character(c) => pin_key(&keys_ui, &c),
                _ => {}
            },
            div { class: "flex justify-center gap-2 wide:gap-2.5",
                for i in 0..6i32 {
                    PinSlot {
                        key: "{i}",
                        state: if i < s.pin_len { if s.show_pin { 2 } else { 1 } } else if i == s.pin_len { 3 } else { 0 },
                        digit: s.pin_digits.get(i as usize).cloned().unwrap_or_default(),
                        error: !s.error.is_empty() && s.pin_len == 0,
                    }
                }
            }
            div { class: "flex justify-center",
                button {
                    r#type: "button",
                    class: "flex items-center gap-1.5 text-sm text-muted hover:text-link",
                    onclick: move |_| {
                        let a = show_ui.global::<AuthState>();
                        a.set_show_pin(!a.get_show_pin());
                        refocus();
                    },
                    Icon { name: eye, size: 16 }
                    if s.show_pin { "Hide PIN" } else { "Show PIN" }
                }
            }
            div { class: "grid grid-cols-3 gap-2.5",
                for d in digits {
                    KeypadBtn { key: "{d}", text: d, enabled: !s.busy, onpress: press }
                }
                span {}
                KeypadBtn { text: "0", enabled: !s.busy, onpress: press }
                KeypadBtn { text: "", enabled: !s.busy, onpress: press }
            }
        }
    }
}

#[component]
fn KeypadBtn(text: &'static str, enabled: bool, onpress: EventHandler<&'static str>) -> Element {
    let look = if text.is_empty() {
        "bg-transparent hover:bg-primary-soft active:bg-primary-soft-2 text-muted"
    } else {
        "bg-glass-soft hover:bg-primary-soft active:bg-primary-soft-2 border border-glass-edge"
    };
    let opacity = if enabled { "" } else { "opacity-50" };
    rsx! {
        button {
            r#type: "button",
            tabindex: "-1",
            "aria-label": if text.is_empty() { "Delete digit" } else { text },
            disabled: !enabled,
            class: "flex h-[54px] min-w-16 items-center justify-center rounded-full text-[22px] font-semibold transition-colors duration-75 {look} {opacity}",
            onclick: move |_| onpress.call(text),
            if text.is_empty() {
                Icon { name: "backspace", size: 24 }
            } else {
                "{text}"
            }
        }
    }
}

#[component]
fn PinSlot(state: i32, digit: String, error: bool) -> Element {
    let look = match (state, error) {
        (_, true) => "border-2 border-danger",
        (3, _) => "border-2 border-primary bg-glass-strong",
        (0, _) => "border border-glass-edge bg-neutral-soft",
        _ => "border border-glass-edge bg-primary-soft",
    };
    let fill = match state {
        0 => "bg-neutral-soft",
        3 => "bg-glass-strong",
        _ => "bg-primary-soft",
    };
    rsx! {
        div { class: "flex h-14 w-[min(46px,calc((100vw-140px)/6))] items-center justify-center rounded-[14px] transition-colors duration-100 {fill} {look}",
            match state {
                2 => rsx! { span { class: "text-[22px] font-bold text-link", "{digit}" } },
                1 => rsx! { span { class: "h-3.5 w-3.5 rounded-full bg-primary" } },
                3 => rsx! { span { class: "h-[22px] w-0.5 animate-pulse bg-primary" } },
                _ => rsx! { span { class: "h-2 w-2 rounded-full bg-subtle/50" } },
            }
        }
    }
}

#[component]
fn RecoveryKeyView() -> Element {
    let ui = use_ui();
    let s = ui.global::<AuthState>().read().clone();
    let copy = ui.global::<Api>();
    let cont = ui.global::<Api>();
    let check_ui = ui.clone();
    let key = s.recovery_key.clone();
    rsx! {
        div { class: "flex flex-col gap-4",
            div { class: "flex flex-col gap-3 rounded-md border border-glass-edge bg-glass-soft p-[18px]",
                div { class: "text-center font-mono text-[15px] font-bold tracking-[1px] break-all wide:text-[18px] select-text", "{s.recovery_key}" }
                div { class: "flex justify-center",
                    Btn {
                        kind: "secondary",
                        small: true,
                        icon: "copy",
                        text: "Copy key",
                        onclick: move |_| copy.invoke_copy_text(key.clone()),
                    }
                }
            }
            InfoBanner {
                tone: "warn",
                text: "Write this key down or store it in a password manager. It is the only way to reset your PIN, and it is shown only once. Each time it is used, a new key is issued.",
            }
            label { class: "flex cursor-pointer items-center gap-2.5 text-base",
                input {
                    r#type: "checkbox",
                    class: "h-[18px] w-[18px] accent-[#5ba9cc]",
                    checked: s.key_saved,
                    onchange: move |e| check_ui.global::<AuthState>().set_key_saved(e.checked()),
                }
                "I have saved my recovery key somewhere safe"
            }
            Btn {
                text: "Continue to OpenBill",
                enabled: s.key_saved,
                onclick: move |_| cont.invoke_auth_continue(),
            }
        }
    }
}

#[component]
fn RecoveryKeyInput() -> Element {
    let ui = use_ui();
    let s = ui.global::<AuthState>().read().clone();
    let edit = ui.global::<AuthState>();
    let go = ui.global::<Api>();
    let go2 = ui.global::<Api>();
    rsx! {
        div { class: "flex flex-col gap-3.5",
            input {
                class: "ob-input h-control text-lg",
                placeholder: "XXXXX-XXXXX-XXXXX-XXXXX-XXXXX",
                value: s.key_input.clone(),
                onmounted: move |e| async move {
                    let _ = e.set_focus(true).await;
                },
                oninput: move |e| edit.set_key_input(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        go.invoke_auth_continue();
                    }
                },
            }
            Btn {
                text: "Verify recovery key",
                enabled: !s.key_input.is_empty() && !s.busy,
                onclick: move |_| go2.invoke_auth_continue(),
            }
        }
    }
}

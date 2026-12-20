use dioxus::prelude::*;

use super::icons;
use super::use_ui;
use crate::bridge::{Forms, MainWindow};

#[component]
pub fn Icon(
    name: &'static str,
    #[props(default = 18)] size: u32,
    #[props(default)] class: String,
) -> Element {
    rsx! {
        span {
            class: "ob-icon {class}",
            style: "width:{size}px;height:{size}px",
            "aria-hidden": "true",
            {icons::lucide(name, size as usize)}
        }
    }
}

#[component]
pub fn Btn(
    #[props(default)] text: String,
    #[props(default)] icon: &'static str,
    #[props(default = "primary")] kind: &'static str,
    #[props(default = true)] enabled: bool,
    #[props(default)] small: bool,

    #[props(default)] wide_text: bool,
    #[props(default)] class: String,
    onclick: EventHandler<()>,
) -> Element {
    let look = if !enabled {
        match kind {
            "primary" | "danger" => "bg-neutral-soft text-subtle border border-accent-border",
            "secondary" => "bg-glass-soft text-subtle border border-glass-edge",
            _ => "bg-transparent text-subtle",
        }
    } else {
        match kind {
            "primary" => {
                "bg-primary hover:bg-primary-hover text-on-primary border border-accent-border shadow-glow"
            }
            "danger" => "bg-danger hover:bg-danger-hover text-ink border border-accent-border",
            "secondary" => {
                "bg-glass-soft hover:bg-glass-strong active:bg-primary-soft text-text border border-glass-edge"
            }
            "danger-ghost" => "bg-transparent hover:bg-danger-soft text-danger-fg",
            _ => {
                "bg-transparent hover:bg-primary-soft active:bg-primary-soft-2 text-link hover:text-link-hover"
            }
        }
    };
    let size = match (small, text.is_empty(), wide_text) {
        (true, true, _) => "h-control-sm w-[var(--ob-control-sm)] text-sm",
        (true, false, false) => "h-control-sm px-2.5 text-sm",
        (true, false, true) => {
            "h-control-sm w-[var(--ob-control-sm)] wide:w-auto wide:px-2.5 text-sm"
        }
        (false, true, _) => "h-control w-[var(--ob-control)] text-base",
        (false, false, false) => "h-control pl-3.5 pr-4 text-base",
        (false, false, true) => {
            "h-control w-[var(--ob-control)] wide:w-auto wide:pl-3.5 wide:pr-4 text-base"
        }
    };
    let text_class = if wide_text { "hidden wide:inline" } else { "" };
    let icon_size = if small { 15 } else { 17 };
    rsx! {
        button {
            r#type: "button",
            class: "inline-flex shrink-0 items-center justify-center gap-[7px] rounded-full font-semibold whitespace-nowrap transition-colors duration-100 {look} {size} {class}",
            disabled: !enabled,
            title: if text.is_empty() { None } else { Some(text.clone()) },
            onclick: move |e| {
                e.stop_propagation();
                if enabled {
                    onclick.call(());
                }
            },
            if !icon.is_empty() {
                Icon { name: icon, size: icon_size }
            }
            if !text.is_empty() {
                span { class: text_class, "{text}" }
            }
        }
    }
}

#[component]
pub fn Card(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        div { class: "glass flex flex-col gap-3.5 p-[22px] {class}", {children} }
    }
}

#[component]
pub fn SectionTitle(text: String, #[props(default)] sub: String, children: Element) -> Element {
    rsx! {
        div { class: "flex items-start gap-2",
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                div { class: "text-lg font-bold", "{text}" }
                if !sub.is_empty() {
                    div { class: "text-sm text-muted", "{sub}" }
                }
            }
            {children}
        }
    }
}

#[component]
pub fn Label(text: String) -> Element {
    rsx! {
        div { class: "text-sm font-semibold text-muted", "{text}" }
    }
}

fn field_error(ui: &MainWindow, key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    let forms = ui.global::<Forms>();
    forms.invoke_error_for(key.to_string(), forms.get_errors_version())
}

fn field_edited(ui: &MainWindow, key: &str) {
    if !key.is_empty() {
        ui.global::<Forms>().invoke_edited(key.to_string());
    }
}

#[component]
fn FieldNote(error: String, hint: String) -> Element {
    rsx! {
        if !error.is_empty() {
            div { class: "pt-[5px] text-xs font-semibold text-danger-fg", role: "alert", "{error}" }
        } else if !hint.is_empty() {
            div { class: "pt-[5px] text-xs text-muted", "{hint}" }
        }
    }
}

#[component]
pub fn Field(
    #[props(default)] label: String,
    #[props(default)] placeholder: String,
    #[props(default)] hint: String,
    #[props(default)] field: String,
    #[props(default = "text")] input_type: &'static str,
    #[props(default)] align_right: bool,
    #[props(default)] read_only: bool,
    #[props(default)] autofocus: bool,
    #[props(default)] class: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] onaccept: Option<EventHandler<String>>,
) -> Element {
    let ui = use_ui();
    let error = field_error(&ui, &field);
    let (kind, mode) = match input_type {
        "password" => ("password", "text"),
        "decimal" => ("text", "decimal"),
        "number" => ("text", "numeric"),
        _ => ("text", "text"),
    };
    let align = if align_right { "text-right" } else { "" };
    let key2 = field.clone();
    let invalid = if error.is_empty() { "false" } else { "true" };
    rsx! {
        label { class: "flex min-w-0 flex-1 basis-[140px] flex-col {class}",
            if !label.is_empty() {
                div { class: "pb-1.5", Label { text: label } }
            }
            input {
                class: "ob-input h-control {align}",
                r#type: kind,
                inputmode: mode,
                placeholder,
                readonly: read_only,
                value,
                "data-key": field.clone(),
                "aria-invalid": invalid,
                onmounted: move |e| async move {
                    if autofocus {
                        let _ = e.set_focus(true).await;
                    }
                },
                oninput: move |e| {
                    field_edited(&ui, &key2);
                    oninput.call(e.value());
                },
                onkeydown: move |e| {
                    if e.key() == Key::Enter
                        && let Some(f) = onaccept
                    {
                        f.call(String::new());
                    }
                },
            }
            FieldNote { error, hint }
        }
    }
}

#[component]
pub fn AreaField(
    #[props(default)] label: String,
    #[props(default)] placeholder: String,
    #[props(default)] hint: String,
    #[props(default)] field: String,
    #[props(default = 84)] height: u32,
    #[props(default)] mono: bool,
    value: String,
    oninput: EventHandler<String>,
) -> Element {
    let ui = use_ui();
    let error = field_error(&ui, &field);
    let font = if mono { "font-mono text-sm" } else { "" };
    let key2 = field.clone();
    let invalid = if error.is_empty() { "false" } else { "true" };
    rsx! {
        label { class: "flex min-w-0 flex-1 basis-[140px] flex-col",
            if !label.is_empty() {
                div { class: "pb-1.5", Label { text: label } }
            }
            textarea {
                class: "ob-input {font}",
                style: "height:{height}px",
                placeholder,
                value,
                "data-key": field.clone(),
                "aria-invalid": invalid,
                oninput: move |e| {
                    field_edited(&ui, &key2);
                    oninput.call(e.value());
                },
            }
            FieldNote { error, hint }
        }
    }
}

#[component]
pub fn SelectField(
    #[props(default)] label: String,
    #[props(default)] hint: String,
    #[props(default)] field: String,
    #[props(default)] placeholder: String,
    options: Vec<String>,
    selected: i32,
    onselect: EventHandler<i32>,
) -> Element {
    let ui = use_ui();
    let error = field_error(&ui, &field);
    let key2 = field.clone();
    let invalid = if error.is_empty() { "false" } else { "true" };
    rsx! {
        label { class: "flex min-w-0 flex-1 basis-[140px] flex-col",
            if !label.is_empty() {
                div { class: "pb-1.5", Label { text: label } }
            }
            select {
                class: "ob-input h-control",
                "data-key": field.clone(),
                "aria-invalid": invalid,
                onchange: move |e| {
                    field_edited(&ui, &key2);
                    onselect.call(e.value().parse::<i32>().unwrap_or(-1));
                },
                if selected < 0 {
                    option { value: "-1", selected: true, disabled: true, "{placeholder}" }
                }
                for (i, o) in options.iter().enumerate() {
                    option { key: "{i}", value: "{i}", selected: i as i32 == selected, "{o}" }
                }
            }
            FieldNote { error, hint }
        }
    }
}

#[component]
pub fn FormRow(children: Element) -> Element {
    rsx! {
        div { class: "flex flex-col gap-3.5 wide:flex-row wide:gap-3 wide:items-start", {children} }
    }
}

#[component]
pub fn StatusPill(status: String, label: String) -> Element {
    let look = match status.as_str() {
        "paid" => "bg-success text-ink border-accent-border",
        "confirmed" => "bg-warning text-ink border-accent-border",
        "cancelled" | "overdue" => "bg-danger text-ink border-accent-border",
        _ => "bg-neutral-soft text-muted border-border",
    };
    rsx! {
        span { class: "inline-flex h-[22px] shrink-0 items-center rounded-full border px-[9px] text-xs font-bold whitespace-nowrap {look}",
            "{label}"
        }
    }
}

#[component]
pub fn Avatar(initials: String, #[props(default = 36)] size: u32) -> Element {
    let font = (size as f32 * 0.38).round();
    rsx! {
        span {
            class: "inline-flex shrink-0 items-center justify-center rounded-full border border-accent-border bg-badge font-bold text-ink",
            style: "width:{size}px;height:{size}px;font-size:{font}px",
            "{initials}"
        }
    }
}

#[component]
pub fn KpiCard(
    label: String,
    value: String,
    #[props(default)] hint: String,
    #[props(default = "neutral".to_string())] tone: String,
    #[props(default)] icon: &'static str,
) -> Element {
    let (accent, soft) = match tone.as_str() {
        "good" => ("text-success-fg", "bg-success-soft"),
        "warn" => ("text-warning-fg", "bg-warning-soft"),
        "bad" => ("text-danger-fg", "bg-danger-soft"),
        _ => ("text-link", "bg-primary-soft"),
    };
    let hint_color = if tone == "neutral" {
        "text-muted"
    } else {
        accent
    };
    rsx! {
        div { class: "glass flex min-w-[160px] flex-1 gap-3.5 p-[18px]",
            if !icon.is_empty() {
                span { class: "flex h-[42px] w-[42px] shrink-0 items-center justify-center rounded-full {soft} {accent}",
                    Icon { name: icon, size: 20 }
                }
            }
            div { class: "flex min-w-0 flex-col gap-1",
                div { class: "truncate text-sm text-muted", "{label}" }
                div { class: "truncate text-[calc(var(--ob-fs-xl)+2px)] font-bold", "{value}" }
                div { class: "truncate text-xs {hint_color}", "{hint}" }
            }
        }
    }
}

#[component]
pub fn PageHeader(title: String, #[props(default)] sub: String, children: Element) -> Element {
    rsx! {
        div { class: "flex flex-wrap items-center justify-between gap-2.5",
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                h1 { class: "m-0 truncate text-xl font-bold wide:text-2xl", "{title}" }
                if !sub.is_empty() {
                    div { class: "truncate text-base text-muted", "{sub}" }
                }
            }
            div { class: "flex flex-wrap items-center justify-end gap-2", {children} }
        }
    }
}

#[component]
pub fn EmptyState(
    icon: &'static str,
    title: String,
    message: String,
    children: Element,
) -> Element {
    rsx! {
        div { class: "flex flex-col items-center gap-2.5 p-8 text-center",
            span { class: "flex h-16 w-16 items-center justify-center rounded-full bg-primary-soft text-link",
                Icon { name: icon, size: 28 }
            }
            div { class: "text-lg font-bold", "{title}" }
            div { class: "max-w-md text-base text-muted", "{message}" }
            div { class: "flex justify-center gap-2", {children} }
        }
    }
}

#[component]
pub fn SearchBox(
    #[props(default = "Search".to_string())] placeholder: String,
    value: String,
    oninput: EventHandler<String>,
) -> Element {
    rsx! {
        label { class: "flex h-control min-w-[180px] shrink-0 items-center gap-2 rounded-full border border-glass-edge bg-glass-strong pr-2.5 pl-4 shadow-glass focus-within:border-2 focus-within:border-primary",
            Icon { name: "search", size: 16, class: "text-subtle" }
            input {
                class: "min-w-0 flex-1 border-0 bg-transparent text-base outline-none placeholder:text-subtle",
                r#type: "search",
                placeholder,
                value,
                oninput: move |e| oninput.call(e.value()),
            }
        }
    }
}

#[component]
pub fn Chip(text: String, active: bool, onclick: EventHandler<()>) -> Element {
    let look = if active {
        "bg-primary hover:bg-primary-hover text-on-primary border-accent-border"
    } else {
        "bg-glass-soft hover:bg-glass-strong text-text border-glass-edge"
    };
    rsx! {
        button {
            r#type: "button",
            class: "h-8 shrink-0 rounded-full border px-3.5 text-sm font-semibold whitespace-nowrap transition-colors duration-100 {look}",
            onclick: move |_| onclick.call(()),
            "{text}"
        }
    }
}

#[component]
pub fn Toggle(
    checked: bool,
    #[props(default = true)] enabled: bool,
    #[props(default)] label: String,
    ontoggle: EventHandler<bool>,
) -> Element {
    let track = if !enabled {
        "bg-neutral-soft border-glass-edge"
    } else if checked {
        "bg-primary hover:bg-primary-hover border-accent-border"
    } else {
        "bg-neutral-soft hover:bg-glass-strong border-glass-edge"
    };
    let knob = if checked {
        "translate-x-[20px]"
    } else {
        "translate-x-0"
    };
    rsx! {
        button {
            r#type: "button",
            role: "switch",
            "aria-checked": if checked { "true" } else { "false" },
            "aria-label": label,
            disabled: !enabled,
            class: "relative h-7 w-12 shrink-0 rounded-full border transition-colors duration-100 {track}",
            onclick: move |_| {
                if enabled {
                    ontoggle.call(!checked);
                }
            },
            span { class: "absolute top-[2px] left-[2px] h-[22px] w-[22px] rounded-full border border-accent-border bg-knob shadow-knob transition-transform duration-100 ease-out {knob}" }
        }
    }
}

#[component]
pub fn PageScroll(children: Element) -> Element {
    rsx! {
        div { class: "ob-scroll h-full",
            div { class: "mx-auto flex max-w-[1200px] flex-col gap-[18px] p-4 wide:p-6", {children} }
        }
    }
}

#[component]
pub fn Modal(
    title: String,
    #[props(default)] sub: String,
    #[props(default = 520)] width: u32,
    onclose: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        div {
            class: "fixed inset-0 z-40 flex items-end justify-center bg-scrim wide:items-center",
            tabindex: "-1",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    onclose.call(());
                }
            },
            onmounted: move |e| async move {
                let _ = e.set_focus(true).await;
            },
            div {
                class: "ob-scroll ob-rise flex max-h-[calc(100%-24px)] w-full flex-col gap-4 rounded-t-[26px] border border-glass-edge bg-dialog p-6 pt-3 shadow-dialog wide:mx-3 wide:rounded-[26px] wide:pt-6",
                style: "max-width:{width}px",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": title.clone(),
                onclick: move |e| e.stop_propagation(),
                div { class: "flex justify-center wide:hidden",
                    span { class: "h-1 w-10 rounded-sm bg-border" }
                }
                div { class: "flex items-start gap-3",
                    div { class: "flex min-w-0 flex-1 flex-col gap-1",
                        div { class: "text-xl font-bold", "{title}" }
                        if !sub.is_empty() {
                            div { class: "text-base text-muted", "{sub}" }
                        }
                    }
                    Btn { kind: "ghost", icon: "close", small: true, onclick: move |_| onclose.call(()) }
                }
                {children}
            }
        }
    }
}

#[component]
pub fn ErrorBanner(text: String) -> Element {
    rsx! {
        if !text.is_empty() {
            div {
                class: "flex items-start gap-2 rounded-sm border border-danger/55 bg-danger-soft p-2.5 pl-3 text-sm",
                role: "alert",
                Icon { name: "alert", size: 16, class: "text-danger-fg mt-px" }
                span { class: "flex-1", "{text}" }
            }
        }
    }
}

#[component]
pub fn InfoBanner(text: String, #[props(default = "info".to_string())] tone: String) -> Element {
    let (look, icon, icon_color) = if tone == "warn" {
        (
            "bg-warning-soft border-warning/50",
            "alert",
            "text-warning-fg",
        )
    } else {
        ("bg-primary-soft border-primary/50", "info", "text-link")
    };
    rsx! {
        div { class: "flex items-start gap-2.5 rounded-sm border p-3 text-sm {look}",
            Icon { name: icon, size: 16, class: "{icon_color} mt-px" }
            span { class: "flex-1", "{text}" }
        }
    }
}

#[component]
pub fn RatioBar(ratio: f32, #[props(default = "bg-primary")] fill: &'static str) -> Element {
    let pct = (ratio.clamp(0.0, 1.0) * 100.0).round();
    rsx! {
        div { class: "h-2 w-full overflow-hidden rounded bg-neutral-soft",
            div { class: "h-full rounded transition-[width] duration-400 ease-out {fill}", style: "width:{pct}%" }
        }
    }
}

#[component]
pub fn Divider() -> Element {
    rsx! {
        div { class: "h-px w-full shrink-0 bg-border" }
    }
}

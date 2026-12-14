use crate::acp::{
    AcpAgentProfile, AcpConfigPicker, AcpConnection, AcpEvent, load_agent_profiles,
    save_agent_profiles,
};
use crate::ai_context::build_graph_context;
use crate::charts::icicle::IcicleLayout;
use crate::charts::render::{paint_icicle, paint_sunburst, paint_treemap};
use crate::charts::sunburst::{SunburstConfig, SunburstLayout};
use crate::charts::treemap::TreemapLayout;
use crate::drives::{DriveInfo, list_drives};
use crate::icons::{IconKind, icon};
use crate::scanner::{
    IgnorePreset, ProgressSnapshot, ScanProgress, ScannerConfig, is_path_like_ignore,
    load_scanner_config, save_scanner_config, scan_directory, trim_working_set,
};
use crate::theme::{ChartMode, ColorStyle, ThemeMode, ZedTheme, sector_color};
use crate::tree::{DirTree, NO_PARENT, format_bytes, format_count};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeftPanelTab {
    Drives,
    Folders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropdownKind {
    ChartMode,
    Theme,
    Palette,
    FontFamily,
    ChatAgent,
    ChatModel,
    ChatThinking,
    MenuDiskk,
    MenuFile,
    MenuView,
    MenuGo,
    MenuHelp,
}

const FONT_PRESETS: [&str; 6] = [
    "IBM Plex Sans",
    "Segoe UI",
    "Inter",
    "Cascadia Code",
    "Consolas",
    "Arial",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveInput {
    None,
    Chat,
    AgentName,
    AgentCommand,
    AgentArgs,
    CustomFont,
    CustomIgnore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChatRole {
    User,
    Assistant,
    System,
}

#[derive(Debug, Clone)]
struct ChatMessage {
    role: ChatRole,
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsCategory {
    General,
    Appearance,
    Graph,
    Scanner,
    Ai,
    Controls,
}

impl SettingsCategory {
    const ALL: [SettingsCategory; 6] = [
        SettingsCategory::General,
        SettingsCategory::Appearance,
        SettingsCategory::Graph,
        SettingsCategory::Scanner,
        SettingsCategory::Ai,
        SettingsCategory::Controls,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsCategory::General => "General",
            SettingsCategory::Appearance => "Appearance",
            SettingsCategory::Graph => "Graph & Charts",
            SettingsCategory::Scanner => "Scanner & Memory",
            SettingsCategory::Ai => "AI & ACP Agents",
            SettingsCategory::Controls => "Controls",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            SettingsCategory::General => "General Settings",
            SettingsCategory::Appearance => "Theme, Palette & Labels",
            SettingsCategory::Graph => "Sunburst, Treemap & Icicle Layout",
            SettingsCategory::Scanner => "Parallel Traversal, Exclusions & RAM Limits",
            SettingsCategory::Ai => "Configure Agent Client Protocol (ACP) Chatbots",
            SettingsCategory::Controls => "Mouse & Navigation Bindings",
        }
    }
}

#[derive(Debug, Clone)]
struct HoveredItem {
    index: usize,
    node_id: Option<u32>,
    label: String,
    size: u64,
    is_free_space: bool,
    cursor_local: Point<Pixels>,
}

#[derive(Debug, Clone)]
struct ContextMenuState {
    node_id: u32,
    position_local: Point<Pixels>,
}

struct ActiveScan {
    target_path: PathBuf,
    progress: Arc<ScanProgress>,
    snapshot: ProgressSnapshot,
}

pub struct DiskkApp {
    drives: Vec<DriveInfo>,
    tree: Option<Arc<DirTree>>,
    focus_id: u32,
    history_back: Vec<u32>,
    history_forward: Vec<u32>,
    hovered: Option<HoveredItem>,
    context_menu: Option<ContextMenuState>,
    chart_mode: ChartMode,
    theme_mode: ThemeMode,
    color_style: ColorStyle,
    ui_font: String,
    draft_custom_font: String,
    sunburst_cfg: SunburstConfig,
    scanner_cfg: ScannerConfig,
    show_left_panel: bool,
    left_tab: LeftPanelTab,
    show_right_panel: bool,
    ai_enabled: bool,
    show_ai_panel: bool,
    show_settings: bool,
    settings_category: SettingsCategory,
    open_dropdown: Option<DropdownKind>,
    active_scan: Option<ActiveScan>,
    status_notice: Option<String>,
    // ACP AI Assistant state
    focus_handle: FocusHandle,
    active_input: ActiveInput,
    acp_profiles: Vec<AcpAgentProfile>,
    selected_agent_idx: usize,
    acp_conn: Option<Arc<AcpConnection>>,
    acp_status: String,
    acp_streaming: bool,
    acp_model_picker: Option<AcpConfigPicker>,
    acp_thinking_picker: Option<AcpConfigPicker>,
    acp_thought_preview: String,
    attach_graph_context: bool,
    chat_messages: Vec<ChatMessage>,
    chat_input: String,
    // Settings "Add Custom ACP Agent" draft fields
    draft_agent_name: String,
    draft_agent_cmd: String,
    draft_agent_args: String,
    draft_ignore_folder: String,
    cached_sunburst: Rc<RefCell<SunburstLayout>>,
    cached_treemap: Rc<RefCell<TreemapLayout>>,
    cached_icicle: Rc<RefCell<IcicleLayout>>,
    canvas_bounds: Rc<RefCell<Bounds<Pixels>>>,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    drag_start_pos: Option<Point<Pixels>>,
    drag_start_pan: (f32, f32),
    did_drag: bool,
}

impl DiskkApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            drives: list_drives(),
            tree: None,
            focus_id: 0,
            history_back: Vec::new(),
            history_forward: Vec::new(),
            hovered: None,
            context_menu: None,
            chart_mode: ChartMode::Sunburst,
            theme_mode: ThemeMode::Dark,
            color_style: ColorStyle::Rainbow,
            ui_font: "IBM Plex Sans".to_string(),
            draft_custom_font: String::new(),
            sunburst_cfg: SunburstConfig::default(),
            scanner_cfg: load_scanner_config(),
            show_left_panel: true,
            left_tab: LeftPanelTab::Drives,
            show_right_panel: true,
            ai_enabled: false,
            show_ai_panel: false,
            show_settings: false,
            settings_category: SettingsCategory::General,
            open_dropdown: None,
            active_scan: None,
            status_notice: None,
            focus_handle: cx.focus_handle(),
            active_input: ActiveInput::None,
            acp_profiles: load_agent_profiles(),
            selected_agent_idx: 0,
            acp_conn: None,
            acp_status: "Disconnected".to_string(),
            acp_streaming: false,
            acp_model_picker: None,
            acp_thinking_picker: None,
            acp_thought_preview: String::new(),
            attach_graph_context: true,
            chat_messages: Vec::new(),
            chat_input: String::new(),
            draft_agent_name: String::new(),
            draft_agent_cmd: String::new(),
            draft_agent_args: String::new(),
            draft_ignore_folder: String::new(),
            cached_sunburst: Rc::new(RefCell::new(SunburstLayout::default())),
            cached_treemap: Rc::new(RefCell::new(TreemapLayout::default())),
            cached_icicle: Rc::new(RefCell::new(IcicleLayout::default())),
            canvas_bounds: Rc::new(RefCell::new(Bounds::default())),
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            drag_start_pos: None,
            drag_start_pan: (0.0, 0.0),
            did_drag: false,
        }
    }

    fn selected_agent(&self) -> Option<&AcpAgentProfile> {
        self.acp_profiles.get(self.selected_agent_idx)
    }

    fn disconnect_acp(&mut self) {
        if let Some(conn) = self.acp_conn.take() {
            conn.disconnect();
        }
        self.acp_streaming = false;
        self.acp_model_picker = None;
        self.acp_thinking_picker = None;
        self.acp_thought_preview.clear();
        self.acp_status = "Disconnected".to_string();
    }

    fn connect_acp(&mut self, cx: &mut Context<Self>) {
        self.disconnect_acp();
        let Some(profile) = self.selected_agent().cloned() else {
            self.acp_status = "No agent configured".to_string();
            cx.notify();
            return;
        };
        let cwd = self
            .tree
            .as_ref()
            .map(|t| t.full_path(self.focus_id))
            .unwrap_or_else(|| {
                std::env::current_dir().unwrap_or_else(|_| {
                    #[cfg(windows)]
                    {
                        PathBuf::from("C:\\")
                    }
                    #[cfg(not(windows))]
                    {
                        PathBuf::from("/")
                    }
                })
            });

        match AcpConnection::spawn(&profile, cwd) {
            Ok(conn) => {
                self.acp_conn = Some(Arc::clone(&conn));
                self.acp_status = format!("Connecting {}…", profile.name);
                cx.notify();

                let poll_conn = Arc::clone(&conn);
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                        let events = poll_conn.drain_events();
                        let alive = poll_conn.is_alive();

                        let keep_going = this
                            .update(cx, |app, cx| {
                                let same = app
                                    .acp_conn
                                    .as_ref()
                                    .map(|c| Arc::ptr_eq(c, &poll_conn))
                                    .unwrap_or(false);
                                if !same {
                                    return false;
                                }
                                let mut changed = false;
                                for ev in events {
                                    changed = true;
                                    match ev {
                                        AcpEvent::Status(s) => app.acp_status = s,
                                        AcpEvent::Connected { .. } => {
                                            app.acp_status = "Connected".to_string();
                                        }
                                        AcpEvent::ConfigUpdated { model, thinking } => {
                                            if let Some(m) = model {
                                                app.acp_model_picker = Some(m);
                                            }
                                            if let Some(t) = thinking {
                                                app.acp_thinking_picker = Some(t);
                                            }
                                        }
                                        AcpEvent::ThoughtChunk(chunk) => {
                                            app.acp_thought_preview.push_str(&chunk);
                                            if app.acp_thought_preview.len() > 160 {
                                                let tail = app
                                                    .acp_thought_preview
                                                    .chars()
                                                    .rev()
                                                    .take(120)
                                                    .collect::<String>()
                                                    .chars()
                                                    .rev()
                                                    .collect();
                                                app.acp_thought_preview = tail;
                                            }
                                        }
                                        AcpEvent::TextChunk(chunk) => {
                                            app.acp_thought_preview.clear();
                                            if let Some(last) = app.chat_messages.last_mut() {
                                                if last.role == ChatRole::Assistant {
                                                    last.text.push_str(&chunk);
                                                } else {
                                                    app.chat_messages.push(ChatMessage {
                                                        role: ChatRole::Assistant,
                                                        text: chunk,
                                                    });
                                                }
                                            } else {
                                                app.chat_messages.push(ChatMessage {
                                                    role: ChatRole::Assistant,
                                                    text: chunk,
                                                });
                                            }
                                        }
                                        AcpEvent::TurnFinished => {
                                            app.acp_streaming = false;
                                            app.acp_thought_preview.clear();
                                            app.acp_status = "Connected".to_string();
                                        }
                                        AcpEvent::Error(e) => {
                                            app.acp_streaming = false;
                                            app.acp_status = "Error".to_string();
                                            app.chat_messages.push(ChatMessage {
                                                role: ChatRole::System,
                                                text: format!("ACP Error: {}", e),
                                            });
                                        }
                                        AcpEvent::Disconnected => {
                                            app.acp_streaming = false;
                                            app.acp_status = "Disconnected".to_string();
                                        }
                                    }
                                }
                                if changed {
                                    cx.notify();
                                }
                                alive
                            })
                            .unwrap_or(false);
                        if !keep_going {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(e) => {
                self.acp_status = "Failed".to_string();
                self.chat_messages.push(ChatMessage {
                    role: ChatRole::System,
                    text: e,
                });
                cx.notify();
            }
        }
    }

    fn send_chat_prompt(&mut self, raw_prompt: String, cx: &mut Context<Self>) {
        let prompt = raw_prompt.trim().to_string();
        if prompt.is_empty() || self.acp_streaming {
            return;
        }

        // Auto-connect if not connected yet
        let is_ready = self
            .acp_conn
            .as_ref()
            .map(|c| c.is_ready())
            .unwrap_or(false);
        if !is_ready {
            if self.acp_conn.is_none() || !self.acp_conn.as_ref().unwrap().is_alive() {
                self.connect_acp(cx);
            }
            // If spawning failed immediately, don't push an empty Assistant bubble
            if self.acp_conn.is_none() {
                return;
            }
            let pending_prompt = prompt.clone();
            self.chat_messages.push(ChatMessage {
                role: ChatRole::User,
                text: prompt,
            });
            self.acp_streaming = true;
            self.acp_status = "Connecting…".to_string();
            cx.notify();

            cx.spawn(async move |this, cx| {
                // Up to 45s for cold-start `npx -y` ACP agents
                for _ in 0..450 {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    let done = this
                        .update(cx, |app, cx| {
                            let Some(conn) = app.acp_conn.clone() else {
                                app.acp_streaming = false;
                                cx.notify();
                                return true;
                            };
                            if !conn.is_alive() {
                                app.acp_streaming = false;
                                cx.notify();
                                return true;
                            }
                            if conn.is_ready() {
                                let full_prompt = app.compose_prompt_with_context(&pending_prompt);
                                app.acp_status = "Thinking…".to_string();
                                if let Err(e) = conn.send_prompt(&full_prompt) {
                                    app.acp_streaming = false;
                                    app.chat_messages.push(ChatMessage {
                                        role: ChatRole::System,
                                        text: e,
                                    });
                                }
                                cx.notify();
                                return true;
                            }
                            false
                        })
                        .unwrap_or(true);
                    if done {
                        return;
                    }
                }
                let _ = this.update(cx, |app, cx| {
                    app.acp_streaming = false;
                    app.acp_status = "Timeout".to_string();
                    app.chat_messages.push(ChatMessage {
                        role: ChatRole::System,
                        text: "Timed out waiting for ACP agent initialization.".to_string(),
                    });
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        let full_prompt = self.compose_prompt_with_context(&prompt);
        self.chat_messages.push(ChatMessage {
            role: ChatRole::User,
            text: prompt,
        });
        self.acp_streaming = true;
        self.acp_status = "Thinking…".to_string();

        if let Some(conn) = &self.acp_conn {
            if let Err(e) = conn.send_prompt(&full_prompt) {
                self.acp_streaming = false;
                self.acp_status = "Error".to_string();
                self.chat_messages.push(ChatMessage {
                    role: ChatRole::System,
                    text: e,
                });
            }
        }
        cx.notify();
    }

    fn compose_prompt_with_context(&self, user_prompt: &str) -> String {
        if self.attach_graph_context {
            if let Some(tree) = &self.tree {
                let snapshot = build_graph_context(tree, self.focus_id);
                return format!(
                    "You are a helpful disk cleanup & storage advisor inside Diskk (a disk usage analyzer). \
                     Answer directly in plain text using ONLY the disk graph snapshot below; do NOT run shell commands or file tools. \
                     Give concrete, safe advice on what can be uninstalled, cleaned, or archived, and warn against deleting OS files.\n\n\
                     {}\nUser question: {}",
                    snapshot, user_prompt
                );
            }
        }
        format!(
            "Answer directly in plain text without running shell commands or file tools.\n\n{}",
            user_prompt
        )
    }

    fn add_custom_agent(&mut self, cx: &mut Context<Self>) {
        let name = self.draft_agent_name.trim().to_string();
        let cmd = self.draft_agent_cmd.trim().to_string();
        if name.is_empty() || cmd.is_empty() {
            self.status_notice = Some("Enter both Agent Name and Command".to_string());
            cx.notify();
            return;
        }
        let args: Vec<String> = self
            .draft_agent_args
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        let id = format!(
            "custom-{}",
            name.to_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
        );
        self.acp_profiles.push(AcpAgentProfile {
            id,
            name: name.clone(),
            command: cmd,
            args,
            builtin: false,
        });
        self.selected_agent_idx = self.acp_profiles.len() - 1;
        save_agent_profiles(&self.acp_profiles);
        self.draft_agent_name.clear();
        self.draft_agent_cmd.clear();
        self.draft_agent_args.clear();
        self.status_notice = Some(format!("Added ACP agent: {}", name));
        cx.notify();
    }

    fn remove_agent(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.acp_profiles.len() && self.acp_profiles.len() > 1 {
            if self.selected_agent_idx == idx {
                self.disconnect_acp();
            }
            self.acp_profiles.remove(idx);
            if self.selected_agent_idx >= self.acp_profiles.len() {
                self.selected_agent_idx = self.acp_profiles.len() - 1;
            }
            save_agent_profiles(&self.acp_profiles);
            cx.notify();
        }
    }

    fn persist_scanner_config(&self) {
        save_scanner_config(&self.scanner_cfg);
    }

    fn toggle_ignore_preset(&mut self, preset: IgnorePreset, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .scanner_cfg
            .enabled_presets
            .iter()
            .position(|&p| p == preset)
        {
            self.scanner_cfg.enabled_presets.remove(pos);
        } else {
            self.scanner_cfg.enabled_presets.push(preset);
        }
        self.persist_scanner_config();
        if self.tree.is_some() {
            self.status_notice = Some("Updated ignore presets (rescan to apply)".to_string());
        }
        cx.notify();
    }

    fn add_custom_ignore_entry(&mut self, raw: String, cx: &mut Context<Self>) -> bool {
        let trimmed = raw.trim().trim_matches('"').to_string();
        if trimmed.is_empty() {
            self.status_notice = Some("Enter a folder name or path to ignore".to_string());
            cx.notify();
            return false;
        }
        let already_exists = self.scanner_cfg.custom_ignores.iter().any(|existing| {
            if cfg!(windows) {
                existing.eq_ignore_ascii_case(&trimmed)
            } else {
                existing == &trimmed
            }
        });
        if already_exists {
            self.status_notice = Some(format!("Already ignored: {}", trimmed));
            cx.notify();
            return false;
        }
        self.scanner_cfg.custom_ignores.push(trimmed.clone());
        self.persist_scanner_config();
        self.status_notice = Some(format!(
            "Added ignored folder: {}{}",
            trimmed,
            if self.tree.is_some() {
                " (rescan to apply)"
            } else {
                ""
            }
        ));
        cx.notify();
        true
    }

    fn add_custom_ignore_from_draft(&mut self, cx: &mut Context<Self>) {
        let raw = self.draft_ignore_folder.clone();
        if self.add_custom_ignore_entry(raw, cx) {
            self.draft_ignore_folder.clear();
            cx.notify();
        }
    }

    fn remove_custom_ignore(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.scanner_cfg.custom_ignores.len() {
            let removed = self.scanner_cfg.custom_ignores.remove(idx);
            self.persist_scanner_config();
            self.status_notice = Some(format!(
                "Removed ignore rule: {}{}",
                removed,
                if self.tree.is_some() {
                    " (rescan to apply)"
                } else {
                    ""
                }
            ));
            cx.notify();
        }
    }

    fn pick_custom_ignore_folder(&mut self, cx: &mut Context<Self>) {
        let initial = self
            .tree
            .as_ref()
            .map(|t| t.root_path.clone())
            .unwrap_or_else(|| {
                #[cfg(windows)]
                {
                    PathBuf::from("C:\\")
                }
                #[cfg(not(windows))]
                {
                    std::env::var_os("HOME")
                        .map(PathBuf::from)
                        .unwrap_or_else(|| PathBuf::from("/"))
                }
            });

        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_directory(&initial)
                        .set_title("Select folder to ignore")
                        .pick_folder()
                })
                .await;

            if let Some(folder) = picked {
                let _ = this.update(cx, |app, cx| {
                    let s = folder.to_string_lossy().into_owned();
                    app.add_custom_ignore_entry(s, cx);
                });
            }
        })
        .detach();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        let mods = ev.keystroke.modifiers;

        if (mods.control || mods.platform) && key == "," {
            self.show_settings = !self.show_settings;
            self.open_dropdown = None;
            cx.notify();
            return;
        }
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("q") {
            cx.quit();
            return;
        }

        if key == "escape" {
            if self.open_dropdown.is_some() {
                self.open_dropdown = None;
                cx.notify();
            } else if self.show_settings {
                self.show_settings = false;
                self.active_input = ActiveInput::None;
                cx.notify();
            } else if self.context_menu.is_some() {
                self.context_menu = None;
                cx.notify();
            }
            return;
        }

        if self.active_input == ActiveInput::None {
            return;
        }

        // Ctrl+V paste
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("v") {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    let target = match self.active_input {
                        ActiveInput::Chat => &mut self.chat_input,
                        ActiveInput::AgentName => &mut self.draft_agent_name,
                        ActiveInput::AgentCommand => &mut self.draft_agent_cmd,
                        ActiveInput::AgentArgs => &mut self.draft_agent_args,
                        ActiveInput::CustomFont => &mut self.draft_custom_font,
                        ActiveInput::CustomIgnore => &mut self.draft_ignore_folder,
                        ActiveInput::None => return,
                    };
                    target.push_str(&text);
                    cx.notify();
                }
            }
            return;
        }

        if key == "backspace" {
            let target = match self.active_input {
                ActiveInput::Chat => &mut self.chat_input,
                ActiveInput::AgentName => &mut self.draft_agent_name,
                ActiveInput::AgentCommand => &mut self.draft_agent_cmd,
                ActiveInput::AgentArgs => &mut self.draft_agent_args,
                ActiveInput::CustomFont => &mut self.draft_custom_font,
                ActiveInput::CustomIgnore => &mut self.draft_ignore_folder,
                ActiveInput::None => return,
            };
            target.pop();
            cx.notify();
            return;
        }

        if key == "enter" {
            match self.active_input {
                ActiveInput::Chat => {
                    if mods.shift {
                        self.chat_input.push('\n');
                        cx.notify();
                    } else {
                        let msg = std::mem::take(&mut self.chat_input);
                        self.send_chat_prompt(msg, cx);
                    }
                }
                ActiveInput::AgentName | ActiveInput::AgentCommand | ActiveInput::AgentArgs => {
                    self.add_custom_agent(cx);
                }
                ActiveInput::CustomFont => {
                    let f = self.draft_custom_font.trim().to_string();
                    if !f.is_empty() {
                        self.ui_font = f;
                        self.draft_custom_font.clear();
                        cx.notify();
                    }
                }
                ActiveInput::CustomIgnore => {
                    self.add_custom_ignore_from_draft(cx);
                }
                ActiveInput::None => {}
            }
            return;
        }

        if !mods.control && !mods.alt && !mods.platform {
            if let Some(ch) = &ev.keystroke.key_char {
                if !ch.chars().all(|c| c.is_control()) {
                    let target = match self.active_input {
                        ActiveInput::Chat => &mut self.chat_input,
                        ActiveInput::AgentName => &mut self.draft_agent_name,
                        ActiveInput::AgentCommand => &mut self.draft_agent_cmd,
                        ActiveInput::AgentArgs => &mut self.draft_agent_args,
                        ActiveInput::CustomFont => &mut self.draft_custom_font,
                        ActiveInput::CustomIgnore => &mut self.draft_ignore_folder,
                        ActiveInput::None => return,
                    };
                    target.push_str(ch);
                    cx.notify();
                }
            }
        }
    }

    fn reset_view(&mut self) {
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = 1.0;
        self.drag_start_pos = None;
        self.did_drag = false;
    }

    fn is_view_transformed(&self) -> bool {
        self.pan_x.abs() > 0.5 || self.pan_y.abs() > 0.5 || (self.zoom - 1.0).abs() > 0.01
    }

    fn clear_chart_caches(&self) {
        *self.cached_sunburst.borrow_mut() = SunburstLayout::default();
        *self.cached_treemap.borrow_mut() = TreemapLayout::default();
        *self.cached_icicle.borrow_mut() = IcicleLayout::default();
        trim_working_set();
    }

    fn theme(&self) -> ZedTheme {
        ZedTheme::for_mode(self.theme_mode)
    }

    fn start_scan(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(scan) = &self.active_scan {
            scan.progress.cancel();
        }
        // Release previous tree & layout buffers before scanning so we never hold two trees in RAM
        self.tree = None;
        self.clear_chart_caches();
        trim_working_set();

        let progress = Arc::new(ScanProgress::new());
        let progress_worker = Arc::clone(&progress);
        let result_slot: Arc<Mutex<Option<DirTree>>> = Arc::new(Mutex::new(None));
        let result_worker = Arc::clone(&result_slot);

        let options = self.scanner_cfg.to_scan_options();
        let scan_path = path.clone();

        std::thread::spawn(move || {
            let tree = scan_directory(scan_path, options, progress_worker);
            if let Ok(mut guard) = result_worker.lock() {
                *guard = Some(tree);
            }
        });

        self.active_scan = Some(ActiveScan {
            target_path: path,
            progress: Arc::clone(&progress),
            snapshot: progress.snapshot(),
        });
        self.hovered = None;
        self.context_menu = None;
        self.status_notice = None;
        cx.notify();

        let progress_poll = Arc::clone(&progress);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;

                let is_done = progress_poll.done.load(std::sync::atomic::Ordering::Acquire);
                let is_cancelled = progress_poll.is_cancelled();

                if is_done {
                    let completed_tree = result_slot.lock().ok().and_then(|mut g| g.take());
                    let _ = this.update(cx, |app, cx| {
                        let same_scan = app
                            .active_scan
                            .as_ref()
                            .map(|s| Arc::ptr_eq(&s.progress, &progress_poll))
                            .unwrap_or(false);
                        if !same_scan {
                            return;
                        }
                        app.active_scan = None;
                        if let Some(tree) = completed_tree {
                            if !is_cancelled || !tree.nodes.is_empty() {
                                app.tree = Some(Arc::new(tree));
                                app.focus_id = 0;
                                app.history_back.clear();
                                app.history_forward.clear();
                                app.hovered = None;
                                app.context_menu = None;
                                app.reset_view();
                                app.left_tab = LeftPanelTab::Folders;
                                app.drives = list_drives();
                                trim_working_set();
                                app.status_notice = if is_cancelled {
                                    Some("Scan stopped (partial results)".to_string())
                                } else {
                                    None
                                };
                            }
                        }
                        cx.notify();
                    });
                    break;
                } else {
                    let snap = progress_poll.snapshot();
                    let keep_polling = this
                        .update(cx, |app, cx| {
                            if let Some(scan) = &mut app.active_scan {
                                if Arc::ptr_eq(&scan.progress, &progress_poll) {
                                    scan.snapshot = snap;
                                    cx.notify();
                                    return true;
                                }
                            }
                            false
                        })
                        .unwrap_or(false);
                    if !keep_polling {
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn stop_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(scan) = &self.active_scan {
            scan.progress.cancel();
            self.status_notice = Some("Stopping scan…".to_string());
            cx.notify();
        }
    }

    fn browse_folder(&mut self, cx: &mut Context<Self>) {
        let initial = self
            .tree
            .as_ref()
            .map(|t| t.full_path(self.focus_id))
            .unwrap_or_else(|| {
                #[cfg(windows)]
                {
                    PathBuf::from("C:\\")
                }
                #[cfg(not(windows))]
                {
                    std::env::var_os("HOME")
                        .map(PathBuf::from)
                        .unwrap_or_else(|| PathBuf::from("/"))
                }
            });

        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_directory(&initial)
                        .set_title("Select folder to analyze")
                        .pick_folder()
                })
                .await;

            if let Some(folder) = picked {
                let _ = this.update(cx, |app, cx| {
                    app.start_scan(folder, cx);
                });
            }
        })
        .detach();
    }

    fn focus_node(&mut self, new_id: u32, cx: &mut Context<Self>) {
        if new_id == self.focus_id {
            return;
        }
        if let Some(tree) = &self.tree {
            if tree.node(new_id).is_some() {
                self.history_back.push(self.focus_id);
                self.history_forward.clear();
                self.focus_id = new_id;
                self.hovered = None;
                self.context_menu = None;
                self.reset_view();
                cx.notify();
            }
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.history_back.pop() {
            self.history_forward.push(self.focus_id);
            self.focus_id = prev;
            self.hovered = None;
            self.context_menu = None;
            self.reset_view();
            cx.notify();
        }
    }

    fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.history_forward.pop() {
            self.history_back.push(self.focus_id);
            self.focus_id = next;
            self.hovered = None;
            self.context_menu = None;
            self.reset_view();
            cx.notify();
        }
    }

    fn go_up(&mut self, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree {
            if let Some(node) = tree.node(self.focus_id) {
                if node.parent != NO_PARENT {
                    let parent = node.parent;
                    self.focus_node(parent, cx);
                }
            }
        }
    }

    fn open_in_explorer(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree {
            let path = tree.full_path(node_id);
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("explorer.exe").arg(&path).spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("open").arg(&path).spawn();
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
            }
            self.status_notice = Some(format!("Opened {}", path.display()));
            self.context_menu = None;
            cx.notify();
        }
    }

    fn copy_node_path(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree {
            let path = tree.full_path(node_id).to_string_lossy().into_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
            self.status_notice = Some(format!("Copied {}", path));
            self.context_menu = None;
            cx.notify();
        }
    }

    fn trash_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if node_id == 0 {
            self.status_notice = Some("Cannot delete the scan root folder".to_string());
            self.context_menu = None;
            cx.notify();
            return;
        }
        let Some(tree_arc) = self.tree.clone() else {
            return;
        };
        let path = tree_arc.full_path(node_id);
        self.context_menu = None;

        match trash::delete(&path) {
            Ok(()) => {
                let mut updated = (*tree_arc).clone();
                let parent_id = updated.node(node_id).map(|n| n.parent).unwrap_or(0);
                updated.remove_node(node_id);
                if updated.is_descendant_of(self.focus_id, node_id) {
                    self.focus_id = if parent_id == NO_PARENT { 0 } else { parent_id };
                }
                self.tree = Some(Arc::new(updated));
                self.hovered = None;
                self.drives = list_drives();
                self.status_notice = Some(format!("Moved to Recycle Bin: {}", path.display()));
            }
            Err(e) => {
                self.status_notice = Some(format!("Delete failed: {}", e));
            }
        }
        cx.notify();
    }

    fn ignore_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if node_id == 0 {
            self.status_notice = Some("Cannot ignore the scan root folder".to_string());
            self.context_menu = None;
            cx.notify();
            return;
        }
        let Some(tree_arc) = self.tree.clone() else {
            return;
        };
        let path = tree_arc.full_path(node_id);
        let path_str = path.to_string_lossy().into_owned();
        self.context_menu = None;

        self.add_custom_ignore_entry(path_str.clone(), cx);

        let mut updated = (*tree_arc).clone();
        let parent_id = updated.node(node_id).map(|n| n.parent).unwrap_or(0);
        updated.remove_node(node_id);
        updated.free_space = tree_arc.free_space;
        if updated.is_descendant_of(self.focus_id, node_id) {
            self.focus_id = if parent_id == NO_PARENT { 0 } else { parent_id };
        }
        self.tree = Some(Arc::new(updated));
        self.hovered = None;
        self.status_notice = Some(format!("Ignored folder: {}", path.display()));
        cx.notify();
    }

    fn hit_test_local(
        &self,
        local_x: f32,
        local_y: f32,
    ) -> Option<(usize, Option<u32>, String, u64, bool)> {
        let tree = self.tree.as_ref()?;
        let lx = local_x - self.pan_x;
        let ly = local_y - self.pan_y;
        match self.chart_mode {
            ChartMode::Sunburst => {
                let layout = self.cached_sunburst.borrow();
                let idx = layout.hit_test(lx, ly)?;
                let s = &layout.sectors[idx];
                Some((idx, s.node_id, s.label(tree).to_string(), s.size, s.is_free_space))
            }
            ChartMode::Treemap => {
                let layout = self.cached_treemap.borrow();
                let idx = layout.hit_test(lx, ly)?;
                let t = &layout.tiles[idx];
                Some((idx, t.node_id, t.label(tree).to_string(), t.size, t.is_free_space))
            }
            ChartMode::Icicle => {
                let layout = self.cached_icicle.borrow();
                let idx = layout.hit_test(lx, ly)?;
                let b = &layout.bars[idx];
                Some((idx, b.node_id, b.label(tree).to_string(), b.size, b.is_free_space))
            }
            ChartMode::List => None,
        }
    }

    /// Native client-side Zed titlebar (`32px`) with menu bar (`Diskk | File | View | Go | Help`),
    /// draggable spacer, and Windows Minimize / Maximize / Close controls.
    fn render_top_strip(
        &self,
        window: &Window,
        theme: &ZedTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_scanning = self.active_scan.is_some();
        let is_maximized = window.is_maximized();

        let menu_diskk = self.titlebar_menu_button(
            "menu-diskk",
            "Diskk",
            DropdownKind::MenuDiskk,
            theme,
            vec![
                self.titlebar_menu_item(
                    "mi-settings",
                    "Open Settings",
                    Some("Ctrl+,"),
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.show_settings = true;
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-theme",
                    "Cycle Theme",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.theme_mode = this.theme_mode.next();
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-trim-ram",
                    "Trim RAM Working Set",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        trim_working_set();
                        this.status_notice = Some("Trimmed process working set".to_string());
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_sep(theme),
                self.titlebar_menu_item(
                    "mi-quit",
                    "Quit Diskk",
                    Some("Ctrl+Q"),
                    theme,
                    cx.listener(|_this, _ev, _window, cx| {
                        cx.quit();
                    }),
                ),
            ],
            cx,
        );

        let mut file_items = vec![
            self.titlebar_menu_item(
                "mi-open-folder",
                "Open Folder…",
                None,
                theme,
                cx.listener(|this, _ev, _window, cx| {
                    this.open_dropdown = None;
                    this.browse_folder(cx);
                }),
            ),
            self.titlebar_menu_item(
                "mi-rescan",
                if is_scanning {
                    "Stop Scan"
                } else {
                    "Rescan Current"
                },
                None,
                theme,
                cx.listener(|this, _ev, _window, cx| {
                    this.open_dropdown = None;
                    if this.active_scan.is_some() {
                        this.stop_scan(cx);
                    } else if let Some(tree) = &this.tree {
                        let p = tree.root_path.clone();
                        this.start_scan(p, cx);
                    } else if let Some(first) = this.drives.first() {
                        let p = PathBuf::from(&first.root_path);
                        this.start_scan(p, cx);
                    }
                }),
            ),
            self.titlebar_menu_item(
                "mi-refresh-drives",
                "Refresh Drives",
                None,
                theme,
                cx.listener(|this, _ev, _window, cx| {
                    this.open_dropdown = None;
                    this.drives = list_drives();
                    cx.notify();
                }),
            ),
        ];
        if !self.drives.is_empty() {
            file_items.push(self.titlebar_menu_sep(theme));
            for (i, d) in self.drives.iter().take(6).enumerate() {
                let root = d.root_path.clone();
                let lbl = format!("Scan {}", d.display_name());
                file_items.push(self.titlebar_menu_item_owned(
                    SharedString::from(format!("mi-drive-{}", i)),
                    lbl,
                    None,
                    theme,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.start_scan(PathBuf::from(&root), cx);
                    }),
                ));
            }
        }
        let menu_file = self.titlebar_menu_button(
            "menu-file",
            "File",
            DropdownKind::MenuFile,
            theme,
            file_items,
            cx,
        );

        let menu_view = self.titlebar_menu_button(
            "menu-view",
            "View",
            DropdownKind::MenuView,
            theme,
            vec![
                self.titlebar_menu_item(
                    "mi-v-sunburst",
                    "Sunburst Chart",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.chart_mode = ChartMode::Sunburst;
                        this.clear_chart_caches();
                        this.reset_view();
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-v-treemap",
                    "Treemap Chart",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.chart_mode = ChartMode::Treemap;
                        this.clear_chart_caches();
                        this.reset_view();
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-v-icicle",
                    "Icicle Chart",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.chart_mode = ChartMode::Icicle;
                        this.clear_chart_caches();
                        this.reset_view();
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-v-list",
                    "Directory List",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.chart_mode = ChartMode::List;
                        this.clear_chart_caches();
                        this.reset_view();
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_sep(theme),
                self.titlebar_menu_item(
                    "mi-v-reset",
                    "Reset Pan & Zoom",
                    Some("Mid-Click"),
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.reset_view();
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-v-left",
                    "Toggle Left Panel",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.show_left_panel = !this.show_left_panel;
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-v-right",
                    "Toggle Graph Inspector",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.show_right_panel = !this.show_right_panel;
                        cx.notify();
                    }),
                ),
            ],
            cx,
        );

        let menu_go = self.titlebar_menu_button(
            "menu-go",
            "Go",
            DropdownKind::MenuGo,
            theme,
            vec![
                self.titlebar_menu_item(
                    "mi-go-back",
                    "Back",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.go_back(cx);
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-go-fwd",
                    "Forward",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.go_forward(cx);
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-go-up",
                    "Parent Folder",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.go_up(cx);
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-go-root",
                    "Scan Root",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.focus_node(0, cx);
                    }),
                ),
            ],
            cx,
        );

        let menu_help = self.titlebar_menu_button(
            "menu-help",
            "Help",
            DropdownKind::MenuHelp,
            theme,
            vec![
                self.titlebar_menu_item(
                    "mi-h-controls",
                    "Controls & Shortcuts",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.show_settings = true;
                        this.settings_category = SettingsCategory::Controls;
                        cx.notify();
                    }),
                ),
                self.titlebar_menu_item(
                    "mi-h-ai",
                    "AI & ACP Agents Setup",
                    None,
                    theme,
                    cx.listener(|this, _ev, _window, cx| {
                        this.open_dropdown = None;
                        this.show_settings = true;
                        this.settings_category = SettingsCategory::Ai;
                        cx.notify();
                    }),
                ),
            ],
            cx,
        );

        let center_label = if let Some(scan) = &self.active_scan {
            let snap = &scan.snapshot;
            format!(
                "Scanning {} · {} · {:.1}s",
                scan.target_path.display(),
                format_bytes(snap.bytes_scanned),
                snap.elapsed_secs
            )
        } else if let Some(tree) = &self.tree {
            if let Some(focus) = tree.node(self.focus_id) {
                format!(
                    "{}  ·  {}",
                    tree.root_path.display(),
                    format_bytes(focus.total_size)
                )
            } else {
                tree.root_path.display().to_string()
            }
        } else {
            String::new()
        };

        div()
            .w_full()
            .h(px(32.0))
            .bg(theme.bg_titlebar)
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            // Left: Zed menu bar (`Diskk  File  View  Go  Help`); on macOS leave room for traffic lights
            .child(
                div()
                    .h_full()
                    .pl(px(if cfg!(target_os = "macos") { 76.0 } else { 4.0 }))
                    .flex()
                    .items_center()
                    .gap(px(1.0))
                    .child(menu_diskk)
                    .child(menu_file)
                    .child(menu_view)
                    .child(menu_go)
                    .child(menu_help),
            )
            // Center: Native OS draggable titlebar region
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_x_hidden()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.text_muted)
                            .child(center_label),
                    ),
            )
            // Right: subtle Stop button when scanning + native Windows Min / Max / Close controls
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .when(is_scanning, |el| {
                        el.child(
                            div()
                                .id("top-stop")
                                .mr(px(6.0))
                                .h(px(20.0))
                                .px(px(8.0))
                                .rounded(px(3.0))
                                .cursor_pointer()
                                .bg(theme.danger)
                                .flex()
                                .items_center()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(0xffffff))
                                .on_click(cx.listener(|this, _ev, _window, cx| this.stop_scan(cx)))
                                .child("Stop"),
                        )
                    })
                    .when(!cfg!(target_os = "macos"), |el| {
                        el.child(
                            div()
                                .id("win-min")
                                .w(px(42.0))
                                .h_full()
                                .window_control_area(WindowControlArea::Min)
                                .hover(|s| s.bg(theme.bg_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(|_ev, window, _cx| {
                                    window.minimize_window();
                                })
                                .child(icon(IconKind::Minus, 16.0, theme.text_secondary)),
                        )
                        .child(
                            div()
                                .id("win-max")
                                .w(px(42.0))
                                .h_full()
                                .window_control_area(WindowControlArea::Max)
                                .hover(|s| s.bg(theme.bg_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(|_ev, window, _cx| {
                                    window.zoom_window();
                                })
                                .child(icon(
                                    if is_maximized {
                                        IconKind::WindowRestore
                                    } else {
                                        IconKind::WindowMaximize
                                    },
                                    16.0,
                                    theme.text_secondary,
                                )),
                        )
                        .child(
                            div()
                                .id("win-close")
                                .w(px(44.0))
                                .h_full()
                                .window_control_area(WindowControlArea::Close)
                                .hover(|s| s.bg(rgb(0xc42b1c)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(|_ev, _window, cx| {
                                    cx.quit();
                                })
                                .child(icon(IconKind::Close, 16.0, theme.text_secondary)),
                        )
                    }),
            )
    }

    fn titlebar_menu_button(
        &self,
        id: &'static str,
        label: &'static str,
        kind: DropdownKind,
        theme: &ZedTheme,
        items: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_open = self.open_dropdown == Some(kind);
        div()
            .relative()
            .h_full()
            .flex()
            .items_center()
            .child(
                div()
                    .id(id)
                    .h(px(24.0))
                    .px(px(7.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .bg(if is_open {
                        theme.bg_selected
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .text_color(if is_open {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.open_dropdown = if this.open_dropdown == Some(kind) {
                            None
                        } else {
                            Some(kind)
                        };
                        cx.notify();
                    }))
                    .child(label),
            )
            .when(is_open, |el| {
                let mut menu = div()
                    .min_w(px(208.0))
                    .p(px(4.0))
                    .rounded(px(5.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                for item in items {
                    menu = menu.child(item);
                }
                el.child(deferred(
                    div()
                        .absolute()
                        .top(px(31.0))
                        .left_0()
                        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                        .child(menu),
                ))
            })
    }

    fn titlebar_menu_item(
        &self,
        id: &'static str,
        label: &'static str,
        shortcut: Option<&'static str>,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        self.titlebar_menu_item_owned(
            SharedString::from(id),
            label.to_string(),
            shortcut,
            theme,
            on_click,
        )
    }

    fn titlebar_menu_item_owned(
        &self,
        id: SharedString,
        label: String,
        shortcut: Option<&'static str>,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .h(px(25.0))
            .px(px(8.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .hover(|s| s.bg(theme.bg_hover))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .on_click(on_click)
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_primary)
                    .child(label),
            )
            .when_some(shortcut, |el, sc| {
                el.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_muted)
                        .child(sc),
                )
            })
            .into_any_element()
    }

    fn titlebar_menu_sep(&self, theme: &ZedTheme) -> AnyElement {
        div()
            .w_full()
            .h(px(1.0))
            .my(px(3.0))
            .bg(theme.border_subtle)
            .into_any_element()
    }

    /// Left Zed dock panel (`218px`, matching `Changes | History` panel in screenshot).
    fn render_left_panel(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let active_root = self
            .active_scan
            .as_ref()
            .map(|s| s.target_path.to_string_lossy().into_owned())
            .or_else(|| {
                self.tree
                    .as_ref()
                    .map(|t| t.root_path.to_string_lossy().into_owned())
            });

        // Flush 2-tab header (0px radius, active tab merges dark, exact `Changes | History` look)
        let tab_header = div()
            .w_full()
            .h(px(31.0))
            .bg(theme.bg_panel)
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .child(
                div()
                    .id("left-tab-drives")
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .border_r_1()
                    .border_color(theme.border_subtle)
                    .bg(if self.left_tab == LeftPanelTab::Drives {
                        theme.bg_editor
                    } else {
                        theme.bg_panel
                    })
                    .hover(|s| {
                        if self.left_tab == LeftPanelTab::Drives {
                            s
                        } else {
                            s.bg(theme.bg_hover)
                        }
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .font_weight(if self.left_tab == LeftPanelTab::Drives {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if self.left_tab == LeftPanelTab::Drives {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    })
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.left_tab = LeftPanelTab::Drives;
                        cx.notify();
                    }))
                    .child("Drives"),
            )
            .child(
                div()
                    .id("left-tab-folders")
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .bg(if self.left_tab == LeftPanelTab::Folders {
                        theme.bg_editor
                    } else {
                        theme.bg_panel
                    })
                    .hover(|s| {
                        if self.left_tab == LeftPanelTab::Folders {
                            s
                        } else {
                            s.bg(theme.bg_hover)
                        }
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .font_weight(if self.left_tab == LeftPanelTab::Folders {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if self.left_tab == LeftPanelTab::Folders {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    })
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.left_tab = LeftPanelTab::Folders;
                        cx.notify();
                    }))
                    .child("Folders"),
            );

        // Sub-header strip (30px, symmetric vertical breathing room around 22px button)
        let sub_header = div()
            .w_full()
            .h(px(30.0))
            .px(px(8.0))
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(match self.left_tab {
                        LeftPanelTab::Drives => format!("{} Volumes", self.drives.len()),
                        LeftPanelTab::Folders => self
                            .tree
                            .as_ref()
                            .map(|t| format!("{} Subfolders", t.children_of(self.focus_id).len()))
                            .unwrap_or_else(|| "Subfolders".to_string()),
                    }),
            )
            .child(self.zed_button(
                "left-browse",
                "Browse…",
                theme,
                cx.listener(|this, _ev, _window, cx| this.browse_folder(cx)),
            ));

        // Body list
        let mut body = div()
            .id("left-panel-scroll")
            .flex_1()
            .w_full()
            .overflow_y_scroll()
            .py(px(2.0))
            .flex()
            .flex_col();

        match self.left_tab {
            LeftPanelTab::Drives => {
                for (i, d) in self.drives.iter().enumerate() {
                    let root = d.root_path.clone();
                    let is_selected = active_root
                        .as_deref()
                        .map(|r| r.eq_ignore_ascii_case(&root))
                        .unwrap_or(false);
                    let frac = d.used_fraction();
                    let bar_col = if frac > 0.90 {
                        theme.danger
                    } else if frac > 0.75 {
                        theme.warning
                    } else {
                        theme.accent
                    };

                    body = body.child(
                        div()
                            .id(SharedString::from(format!("left-drive-{}", i)))
                            .w_full()
                            .px(px(8.0))
                            .py(px(5.0))
                            .cursor_pointer()
                            .bg(if is_selected {
                                theme.bg_selected
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(theme.bg_hover))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.start_scan(PathBuf::from(&root), cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(if is_selected {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(theme.text_primary)
                                            .child(d.display_name()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(theme.text_muted)
                                            .child(format!("{:.0}%", frac * 100.0)),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(3.0))
                                    .rounded(px(1.5))
                                    .bg(theme.bg_editor)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(198.0 * frac))
                                            .rounded(px(1.5))
                                            .bg(bar_col),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_muted)
                                    .child(format!("{} used", format_bytes(d.used_bytes)))
                                    .child(format!("{} free", format_bytes(d.free_bytes))),
                            ),
                    );
                }
            }
            LeftPanelTab::Folders => {
                if let Some(tree) = &self.tree {
                    if let Some(focus) = tree.node(self.focus_id) {
                        let total = focus.total_size.max(1) as f64;
                        let children = tree.children_of(self.focus_id);
                        let count = children.len().min(60).max(1) as f32;
                        for (i, &cid) in children.iter().take(60).enumerate() {
                            if let Some(child) = tree.node(cid) {
                                let frac = (child.total_size as f64 / total) as f32;
                                let dot = sector_color(
                                    self.color_style,
                                    i as f32 / count,
                                    1,
                                    frac,
                                    theme.is_dark(),
                                    false,
                                    false,
                                );
                                body = body.child(
                                    div()
                                        .id(SharedString::from(format!("side-child-{}", cid)))
                                        .h(px(21.0))
                                        .px(px(8.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.bg_hover))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.0))
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.focus_node(cid, cx);
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .overflow_x_hidden()
                                                .child(
                                                    div()
                                                        .w(px(6.0))
                                                        .h(px(6.0))
                                                        .rounded(px(1.5))
                                                        .bg(dot),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.5))
                                                        .text_color(theme.text_primary)
                                                        .child(tree.node_name(cid).to_string()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(theme.text_muted)
                                                .child(format_bytes(child.total_size)),
                                        ),
                                );
                            }
                        }
                    }
                } else {
                    body = body.child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .child("No folder scanned"),
                    );
                }
            }
        }

        // Compact footer matching Zed's bottom panel action row (`master  [Fetch]`)
        let footer = div()
            .w_full()
            .h(px(30.0))
            .px(px(8.0))
            .border_t_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(format!("{} drives", self.drives.len())),
            )
            .child(self.zed_icon_button(
                "left-refresh-drives",
                IconKind::Refresh,
                "Refresh",
                theme,
                cx.listener(|this, _ev, _window, cx| {
                    this.drives = list_drives();
                    cx.notify();
                }),
            ));

        div()
            .w(px(218.0))
            .h_full()
            .bg(theme.bg_panel)
            .border_r_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .child(tab_header)
            .child(sub_header)
            .child(body)
            .child(footer)
    }

    /// Center pane tab bar (`28px`, flush 0px-radius tabs merging seamlessly into `#0f1114` canvas,
    /// matching `← → | produkty.json | AV40IA.webp | .gitignore | +` in Zed screenshot).
    fn render_center_tab_bar(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let can_back = !self.history_back.is_empty();
        let can_fwd = !self.history_forward.is_empty();
        let can_up = self
            .tree
            .as_ref()
            .and_then(|t| t.node(self.focus_id))
            .map(|n| n.parent != NO_PARENT)
            .unwrap_or(false);

        let mut tabs = div().h_full().flex().items_center();
        for mode in ChartMode::ALL {
            let active = self.chart_mode == mode;
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("mode-{}", mode.label())))
                    .h_full()
                    .px(px(12.0))
                    .cursor_pointer()
                    .border_r_1()
                    .border_color(theme.border_subtle)
                    .bg(if active {
                        theme.bg_editor
                    } else {
                        theme.bg_panel
                    })
                    .hover(|s| {
                        if active {
                            s
                        } else {
                            s.bg(theme.bg_hover)
                        }
                    })
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.chart_mode = mode;
                        this.hovered = None;
                        this.context_menu = None;
                        this.clear_chart_caches();
                        this.reset_view();
                        cx.notify();
                    }))
                    .child(mode.label()),
            );
        }

        div()
            .w_full()
            .h(px(31.0))
            .bg(theme.bg_panel)
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .h_full()
                            .px(px(4.0))
                            .border_r_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .items_center()
                            .gap(px(1.0))
                            .child(self.nav_icon_btn(
                                "nav-back",
                                IconKind::ArrowLeft,
                                can_back,
                                theme,
                                cx.listener(|this, _ev, _window, cx| this.go_back(cx)),
                            ))
                            .child(self.nav_icon_btn(
                                "nav-fwd",
                                IconKind::ArrowRight,
                                can_fwd,
                                theme,
                                cx.listener(|this, _ev, _window, cx| this.go_forward(cx)),
                            ))
                            .child(self.nav_icon_btn(
                                "nav-up",
                                IconKind::ArrowUp,
                                can_up,
                                theme,
                                cx.listener(|this, _ev, _window, cx| this.go_up(cx)),
                            )),
                    )
                    .child(tabs),
            )
            .child(
                div()
                    .pr(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .when(self.is_view_transformed(), |el| {
                        el.child(self.zed_button(
                            "btn-reset-view",
                            &format!("{:.0}% · Reset", self.zoom * 100.0),
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.reset_view();
                                cx.notify();
                            }),
                        ))
                    }),
            )
    }

    /// 22px editor breadcrumb row directly inside the `#0f1114` pane (like `.gitignore` row in screenshot).
    fn render_breadcrumb_row(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let mut crumbs = div().flex().items_center().gap(px(1.0)).overflow_x_hidden();
        if let Some(tree) = &self.tree {
            let chain = tree.ancestors(self.focus_id);
            let last_idx = chain.len().saturating_sub(1);
            for (i, nid) in chain.into_iter().enumerate() {
                if tree.node(nid).is_some() {
                    let is_last = i == last_idx;
                    if i > 0 {
                        crumbs = crumbs.child(
                            div()
                                .px(px(2.0))
                                .text_size(px(12.0))
                                .text_color(theme.text_muted)
                                .child("/"),
                        );
                    }
                    crumbs = crumbs.child(
                        div()
                            .id(SharedString::from(format!("crumb-{}", nid)))
                            .px(px(3.0))
                            .py(px(1.0))
                            .rounded(px(2.0))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .text_color(if is_last {
                                theme.text_secondary
                            } else {
                                theme.text_muted
                            })
                            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.focus_node(nid, cx);
                            }))
                            .child(tree.node_name(nid).to_string()),
                    );
                }
            }
        } else {
            crumbs = crumbs.child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_muted)
                    .child("Select a drive on the left or click Open Folder"),
            );
        }

        let stats = self
            .tree
            .as_ref()
            .and_then(|t| t.node(self.focus_id))
            .map(|f| {
                format!(
                    "{} · {} files · {} dirs",
                    format_bytes(f.total_size),
                    format_count(f.file_count as u64),
                    format_count(f.dir_count as u64)
                )
            })
            .unwrap_or_default();

        div()
            .w_full()
            .h(px(26.0))
            .px(px(8.0))
            .bg(theme.bg_editor)
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(crumbs)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(stats),
            )
    }

    fn zed_button(
        &self,
        id: &'static str,
        label: &str,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .h(px(22.0))
            .px(px(7.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .bg(theme.bg_elevated)
            .border_1()
            .border_color(theme.border)
            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
            .flex()
            .items_center()
            .text_size(px(12.0))
            .text_color(theme.text_secondary)
            .on_click(on_click)
            .child(label.to_string())
    }

    fn zed_icon_button(
        &self,
        id: &'static str,
        kind: IconKind,
        label: &str,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .h(px(22.0))
            .px(px(7.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .bg(theme.bg_elevated)
            .border_1()
            .border_color(theme.border)
            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(12.0))
            .text_color(theme.text_secondary)
            .on_click(on_click)
            .child(icon(kind, 15.0, theme.text_secondary))
            .child(label.to_string())
    }

    fn zed_icon_only_btn(
        &self,
        id: &'static str,
        kind: IconKind,
        color: Rgba,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(24.0))
            .h(px(22.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .hover(|s| s.bg(theme.bg_hover))
            .flex()
            .items_center()
            .justify_center()
            .on_click(on_click)
            .child(icon(kind, 17.0, color))
    }

    fn nav_icon_btn(
        &self,
        id: &'static str,
        kind: IconKind,
        enabled: bool,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let col = if enabled {
            theme.text_secondary
        } else {
            theme.text_muted
        };
        div()
            .id(id)
            .w(px(23.0))
            .h(px(22.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| if enabled { s.bg(theme.bg_hover) } else { s })
            .on_click(on_click)
            .child(icon(kind, 16.0, col))
    }

    fn render_welcome(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(theme.bg_editor)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(13.5))
                    .text_color(theme.text_muted)
                    .child("Select a drive in the left panel to start scanning"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(self.zed_button(
                        "welcome-open",
                        "Open Folder…",
                        theme,
                        cx.listener(|this, _ev, _window, cx| this.browse_folder(cx)),
                    ))
                    .when_some(self.drives.first().cloned(), |el, d| {
                        let root = d.root_path.clone();
                        el.child(self.zed_button(
                            "welcome-first-drive",
                            &format!("Scan {}", d.display_name()),
                            theme,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.start_scan(PathBuf::from(&root), cx);
                            }),
                        ))
                    }),
            )
    }

    fn render_scanning_view(
        &self,
        scan: &ActiveScan,
        theme: &ZedTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let snap = &scan.snapshot;
        let files_per_sec = if snap.elapsed_secs > 0.05 {
            (snap.files_scanned as f64 / snap.elapsed_secs) as u64
        } else {
            0
        };

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.bg_editor)
            .child(
                div()
                    .w(px(360.0))
                    .p(px(10.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border_subtle)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .child(format!("Scanning {}", scan.target_path.display())),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_muted)
                                    .child(format!("{:.1}s", snap.elapsed_secs)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(3.0))
                            .bg(theme.bg_editor)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .child(self.stat_col("Scanned", format_bytes(snap.bytes_scanned), theme))
                            .child(self.stat_col("Files", format_count(snap.files_scanned), theme))
                            .child(self.stat_col("Dirs", format_count(snap.dirs_scanned), theme))
                            .child(self.stat_col(
                                "Rate",
                                format!("{}/s", format_count(files_per_sec)),
                                theme,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .overflow_x_hidden()
                            .child(if snap.current_path.is_empty() {
                                "Enumerating filesystem…".to_string()
                            } else {
                                snap.current_path.clone()
                            }),
                    )
                    .child(
                        div().flex().justify_end().child(self.zed_button(
                            "scan-cancel-btn",
                            "Stop",
                            theme,
                            cx.listener(|this, _ev, _window, cx| this.stop_scan(cx)),
                        )),
                    ),
            )
    }

    fn stat_col(&self, label: &str, value: String, theme: &ZedTheme) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_primary)
                    .child(value),
            )
    }

    fn render_list_view(
        &self,
        tree: &DirTree,
        theme: &ZedTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(focus) = tree.node(self.focus_id) else {
            return div().size_full().into_any_element();
        };
        let parent_total = focus.total_size.max(1) as f64;

        let mut rows = div()
            .id("list-scroll")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col();

        rows = rows.child(
            div()
                .w_full()
                .h(px(21.0))
                .px(px(8.0))
                .bg(theme.bg_panel)
                .border_b_1()
                .border_color(theme.border_subtle)
                .flex()
                .items_center()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_muted)
                .child(div().flex_1().child("NAME"))
                .child(div().w(px(120.0)).child("SHARE"))
                .child(div().w(px(78.0)).text_right().child("SIZE"))
                .child(div().w(px(68.0)).text_right().child("FILES"))
                .child(div().w(px(58.0)).text_right().child("DIRS"))
                .child(div().w(px(88.0)).text_right().child("ACTIONS")),
        );

        let children = tree.children_of(self.focus_id);
        let count = children.len().max(1) as f32;
        for (idx, &cid) in children.iter().take(250).enumerate() {
            let Some(child) = tree.node(cid) else {
                continue;
            };
            let frac = (child.total_size as f64 / parent_total).clamp(0.0, 1.0) as f32;
            let swatch = sector_color(
                self.color_style,
                idx as f32 / count,
                1,
                frac,
                theme.is_dark(),
                false,
                false,
            );

            rows = rows.child(
                div()
                    .id(SharedString::from(format!("list-row-{}", cid)))
                    .w_full()
                    .h(px(22.0))
                    .px(px(8.0))
                    .border_b_1()
                    .border_color(theme.border_subtle)
                    .hover(|s| s.bg(theme.bg_hover))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.focus_node(cid, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .overflow_x_hidden()
                            .child(div().w(px(6.0)).h(px(6.0)).rounded(px(1.5)).bg(swatch))
                            .child(
                                div()
                                    .text_color(theme.text_primary)
                                    .child(tree.node_name(cid).to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(120.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .w(px(66.0))
                                    .h(px(3.0))
                                    .rounded(px(1.5))
                                    .bg(theme.bg_panel)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(66.0 * frac))
                                            .rounded(px(1.5))
                                            .bg(swatch),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_muted)
                                    .child(format!("{:.1}%", frac * 100.0)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(78.0))
                            .text_right()
                            .text_color(theme.text_primary)
                            .child(format_bytes(child.total_size)),
                    )
                    .child(
                        div()
                            .w(px(68.0))
                            .text_right()
                            .text_size(px(12.0))
                            .text_color(theme.text_muted)
                            .child(format_count(child.file_count as u64)),
                    )
                    .child(
                        div()
                            .w(px(58.0))
                            .text_right()
                            .text_size(px(12.0))
                            .text_color(theme.text_muted)
                            .child(format_count(child.dir_count as u64)),
                    )
                    .child(
                        div()
                            .w(px(88.0))
                            .flex()
                            .justify_end()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id(SharedString::from(format!("row-open-{}", cid)))
                                    .px(px(4.0))
                                    .py(px(1.0))
                                    .rounded(px(2.0))
                                    .hover(|s| s.bg(theme.bg_selected).text_color(theme.text_primary))
                                    .text_size(px(11.5))
                                    .text_color(theme.text_secondary)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.open_in_explorer(cid, cx);
                                    }))
                                    .child("Open"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("row-trash-{}", cid)))
                                    .px(px(4.0))
                                    .py(px(1.0))
                                    .rounded(px(2.0))
                                    .hover(|s| s.bg(theme.danger).text_color(rgb(0xffffff)))
                                    .text_size(px(11.5))
                                    .text_color(theme.danger)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.trash_node(cid, cx);
                                    }))
                                    .child("Trash"),
                            ),
                    ),
            );
        }

        if focus.own_files_size > 0 {
            let frac = (focus.own_files_size as f64 / parent_total).clamp(0.0, 1.0) as f32;
            rows = rows.child(
                div()
                    .w_full()
                    .h(px(22.0))
                    .px(px(8.0))
                    .border_b_1()
                    .border_color(theme.border_subtle)
                    .flex()
                    .items_center()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(
                        div()
                            .flex_1()
                            .child(format!("(Direct files in {})", tree.node_name(self.focus_id))),
                    )
                    .child(div().w(px(120.0)).child(format!("{:.1}%", frac * 100.0)))
                    .child(
                        div()
                            .w(px(78.0))
                            .text_right()
                            .child(format_bytes(focus.own_files_size)),
                    )
                    .child(
                        div()
                            .w(px(68.0))
                            .text_right()
                            .child(format_count(focus.own_file_count as u64)),
                    )
                    .child(div().w(px(58.0)).text_right().child("-"))
                    .child(div().w(px(88.0))),
            );
        }

        div()
            .size_full()
            .bg(theme.bg_editor)
            .child(rows)
            .into_any_element()
    }

    fn render_chart_canvas(
        &self,
        tree: Arc<DirTree>,
        theme: ZedTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focus_id = self.focus_id;
        let chart_mode = self.chart_mode;
        let sunburst_cfg = self.sunburst_cfg;
        let color_style = self.color_style;
        let hovered_idx = self.hovered.as_ref().map(|h| h.index);
        let pan_x = self.pan_x;
        let pan_y = self.pan_y;
        let zoom = self.zoom;

        let cached_sunburst = Rc::clone(&self.cached_sunburst);
        let cached_treemap = Rc::clone(&self.cached_treemap);
        let cached_icicle = Rc::clone(&self.cached_icicle);
        let canvas_bounds_ref = Rc::clone(&self.canvas_bounds);

        let tree_paint = Arc::clone(&tree);
        let chart_canvas = canvas(
            move |bounds, _window, _cx| {
                *canvas_bounds_ref.borrow_mut() = bounds;
                let w: f32 = f32::from(bounds.size.width) * zoom;
                let h: f32 = f32::from(bounds.size.height) * zoom;
                match chart_mode {
                    ChartMode::Sunburst => {
                        let layout = SunburstLayout::compute(&tree, focus_id, w, h, sunburst_cfg);
                        *cached_sunburst.borrow_mut() = layout;
                    }
                    ChartMode::Treemap => {
                        let layout = TreemapLayout::compute(
                            &tree,
                            focus_id,
                            w,
                            h,
                            sunburst_cfg.draw_depth.min(3),
                            sunburst_cfg.show_free_space,
                        );
                        *cached_treemap.borrow_mut() = layout;
                    }
                    ChartMode::Icicle => {
                        let layout = IcicleLayout::compute(
                            &tree,
                            focus_id,
                            w,
                            h,
                            sunburst_cfg.draw_depth,
                            sunburst_cfg.show_free_space,
                        );
                        *cached_icicle.borrow_mut() = layout;
                    }
                    ChartMode::List => {}
                }
                bounds
            },
            {
                let cached_sunburst = Rc::clone(&self.cached_sunburst);
                let cached_treemap = Rc::clone(&self.cached_treemap);
                let cached_icicle = Rc::clone(&self.cached_icicle);
                move |bounds, _, window, cx| {
                    let ox: f32 = f32::from(bounds.origin.x) + pan_x;
                    let oy: f32 = f32::from(bounds.origin.y) + pan_y;
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        match chart_mode {
                            ChartMode::Sunburst => {
                                let layout = cached_sunburst.borrow();
                                paint_sunburst(
                                    &tree_paint,
                                    &layout,
                                    ox,
                                    oy,
                                    hovered_idx,
                                    sunburst_cfg,
                                    color_style,
                                    &theme,
                                    window,
                                    cx,
                                );
                            }
                            ChartMode::Treemap => {
                                let layout = cached_treemap.borrow();
                                paint_treemap(
                                    &tree_paint,
                                    &layout,
                                    ox,
                                    oy,
                                    hovered_idx,
                                    sunburst_cfg.show_labels,
                                    color_style,
                                    &theme,
                                    window,
                                    cx,
                                );
                            }
                            ChartMode::Icicle => {
                                let layout = cached_icicle.borrow();
                                paint_icicle(
                                    &tree_paint,
                                    &layout,
                                    ox,
                                    oy,
                                    hovered_idx,
                                    sunburst_cfg.show_labels,
                                    color_style,
                                    &theme,
                                    window,
                                    cx,
                                );
                            }
                            ChartMode::List => {}
                        }
                    });
                }
            },
        )
        .size_full();

        let is_panning = self.did_drag && self.drag_start_pos.is_some();

        let mut container = div()
            .id("chart-canvas-wrap")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme.bg_editor)
            .when(is_panning, |d| d.cursor_grabbing())
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                if let Some(start) = this.drag_start_pos {
                    let button_held = matches!(
                        ev.pressed_button,
                        Some(MouseButton::Left) | Some(MouseButton::Middle)
                    );
                    if !button_held {
                        this.drag_start_pos = None;
                        this.did_drag = false;
                    } else {
                        let dx: f32 = (ev.position.x - start.x).into();
                        let dy: f32 = (ev.position.y - start.y).into();
                        if this.did_drag || dx.abs() > 3.5 || dy.abs() > 3.5 {
                            this.did_drag = true;
                            this.hovered = None;
                            this.context_menu = None;
                            this.pan_x = this.drag_start_pan.0 + dx;
                            this.pan_y = this.drag_start_pan.1 + dy;
                            cx.notify();
                            return;
                        }
                    }
                }

                let bounds = *this.canvas_bounds.borrow();
                let lx: f32 = (ev.position.x - bounds.origin.x).into();
                let ly: f32 = (ev.position.y - bounds.origin.y).into();

                let hit = this.hit_test_local(lx, ly);
                let new_hover =
                    hit.map(|(index, node_id, label, size, is_free_space)| HoveredItem {
                        index,
                        node_id,
                        label,
                        size,
                        is_free_space,
                        cursor_local: point(px(lx), px(ly)),
                    });

                let changed = match (&this.hovered, &new_hover) {
                    (Some(a), Some(b)) => {
                        a.index != b.index
                            || (a.cursor_local.x - b.cursor_local.x).abs() > px(4.0)
                            || (a.cursor_local.y - b.cursor_local.y).abs() > px(4.0)
                    }
                    (None, None) => false,
                    _ => true,
                };
                if changed {
                    this.hovered = new_hover;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                    if this.context_menu.is_some() {
                        this.context_menu = None;
                        this.drag_start_pos = None;
                        this.did_drag = false;
                        cx.notify();
                        return;
                    }
                    this.drag_start_pos = Some(ev.position);
                    this.drag_start_pan = (this.pan_x, this.pan_y);
                    this.did_drag = false;
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, _window, cx| {
                    let was_armed = this.drag_start_pos.is_some();
                    let was_drag = this.did_drag;
                    this.drag_start_pos = None;
                    this.did_drag = false;

                    if was_drag {
                        cx.notify();
                        return;
                    }
                    if !was_armed {
                        return;
                    }

                    let bounds = *this.canvas_bounds.borrow();
                    let lx: f32 = (ev.position.x - bounds.origin.x).into();
                    let ly: f32 = (ev.position.y - bounds.origin.y).into();
                    if let Some((_, node_id, _, _, is_free)) = this.hit_test_local(lx, ly) {
                        if is_free {
                            return;
                        }
                        if let Some(nid) = node_id {
                            if nid == this.focus_id {
                                this.go_up(cx);
                            } else {
                                this.focus_node(nid, cx);
                            }
                        }
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, ev: &MouseDownEvent, _window, _cx| {
                    this.context_menu = None;
                    this.drag_start_pos = Some(ev.position);
                    this.drag_start_pan = (this.pan_x, this.pan_y);
                    this.did_drag = false;
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _ev: &MouseUpEvent, _window, cx| {
                    let was_drag = this.did_drag;
                    this.drag_start_pos = None;
                    this.did_drag = false;
                    if !was_drag {
                        this.reset_view();
                    }
                    cx.notify();
                }),
            )
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _window, cx| {
                let delta_y: f32 = ev.delta.pixel_delta(px(24.0)).y.into();
                if delta_y.abs() < 0.01 {
                    return;
                }
                let factor = if delta_y > 0.0 { 1.12 } else { 1.0 / 1.12 };
                let old_zoom = this.zoom;
                let new_zoom = (old_zoom * factor).clamp(0.4, 6.0);
                if (new_zoom - old_zoom).abs() < 1e-4 {
                    return;
                }

                let bounds = *this.canvas_bounds.borrow();
                let lx: f32 = (ev.position.x - bounds.origin.x).into();
                let ly: f32 = (ev.position.y - bounds.origin.y).into();
                let ratio = new_zoom / old_zoom;

                this.pan_x = lx - (lx - this.pan_x) * ratio;
                this.pan_y = ly - (ly - this.pan_y) * ratio;
                this.zoom = new_zoom;
                this.context_menu = None;
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                    let bounds = *this.canvas_bounds.borrow();
                    let lx: f32 = (ev.position.x - bounds.origin.x).into();
                    let ly: f32 = (ev.position.y - bounds.origin.y).into();
                    if let Some((_, Some(nid), _, _, false)) = this.hit_test_local(lx, ly) {
                        this.context_menu = Some(ContextMenuState {
                            node_id: nid,
                            position_local: point(px(lx), px(ly)),
                        });
                    } else {
                        this.context_menu = None;
                    }
                    cx.notify();
                }),
            )
            .child(chart_canvas);

        // Tight Zed tooltip
        if self.context_menu.is_none() {
            if let Some(h) = &self.hovered {
                if let Some(tree) = &self.tree {
                    let bounds = *self.canvas_bounds.borrow();
                    let cw: f32 = bounds.size.width.into();
                    let ch: f32 = bounds.size.height.into();
                    let mut tx: f32 = h.cursor_local.x.into();
                    let mut ty: f32 = h.cursor_local.y.into();
                    tx = (tx + 10.0).min((cw - 220.0).max(6.0));
                    ty = (ty + 10.0).min((ch - 56.0).max(6.0));

                    let focus_total = tree
                        .node(self.focus_id)
                        .map(|n| n.total_size)
                        .unwrap_or(1)
                        .max(1);
                    let pct = (h.size as f64 / focus_total as f64) * 100.0;

                    let meta = if h.is_free_space {
                        format!("{} free", format_bytes(h.size))
                    } else if let Some(nid) = h.node_id {
                        if let Some(n) = tree.node(nid) {
                            format!(
                                "{} ({:.1}%) · {} files · {} dirs",
                                format_bytes(n.total_size),
                                pct,
                                format_count(n.file_count as u64),
                                format_count(n.dir_count as u64)
                            )
                        } else {
                            format_bytes(h.size)
                        }
                    } else {
                        format_bytes(h.size)
                    };

                    container = container.child(
                        div()
                            .absolute()
                            .left(px(tx))
                            .top(px(ty))
                            .max_w(px(250.0))
                            .px(px(6.0))
                            .py(px(3.0))
                            .rounded(px(3.0))
                            .bg(theme.bg_panel)
                            .border_1()
                            .border_color(theme.border)
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .child(h.label.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_secondary)
                                    .child(meta),
                            ),
                    );
                }
            }
        }

        // Tight Zed context menu
        if let Some(menu) = &self.context_menu {
            let nid = menu.node_id;
            let bounds = *self.canvas_bounds.borrow();
            let cw: f32 = bounds.size.width.into();
            let ch: f32 = bounds.size.height.into();
            let mx: f32 = menu.position_local.x.into();
            let my: f32 = menu.position_local.y.into();
            let left = mx.min((cw - 166.0).max(6.0));
            let top = my.min((ch - 140.0).max(6.0));

            let title = self
                .tree
                .as_ref()
                .map(|t| t.node_name(nid).to_string())
                .unwrap_or_default();

            container = container.child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(160.0))
                    .p(px(2.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            cx.stop_propagation();
                            if this.open_dropdown.is_some() {
                                this.open_dropdown = None;
                                cx.notify();
                            }
                        }),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.5))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_muted)
                            .border_b_1()
                            .border_color(theme.border_subtle)
                            .child(title),
                    )
                    .child(self.menu_item(
                        "ctx-zoom",
                        "Zoom Into Folder",
                        theme.text_primary,
                        &theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.focus_node(nid, cx);
                        }),
                    ))
                    .child(self.menu_item(
                        "ctx-open",
                        if cfg!(target_os = "macos") {
                            "Reveal in Finder"
                        } else if cfg!(windows) {
                            "Open in Explorer"
                        } else {
                            "Open in File Manager"
                        },
                        theme.text_primary,
                        &theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.open_in_explorer(nid, cx);
                        }),
                    ))
                    .child(self.menu_item(
                        "ctx-copy",
                        "Copy Full Path",
                        theme.text_primary,
                        &theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.copy_node_path(nid, cx);
                        }),
                    ))
                    .child(self.menu_item(
                        "ctx-ignore",
                        "Ignore Folder",
                        theme.text_secondary,
                        &theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.ignore_node(nid, cx);
                        }),
                    ))
                    .child(div().h(px(1.0)).my(px(1.0)).bg(theme.border_subtle))
                    .child(self.menu_item(
                        "ctx-trash",
                        if cfg!(windows) {
                            "Move to Recycle Bin"
                        } else {
                            "Move to Trash"
                        },
                        theme.danger,
                        &theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.trash_node(nid, cx);
                        }),
                    )),
            );
        }

        container
    }

    fn menu_item(
        &self,
        id: &'static str,
        label: &'static str,
        color: Rgba,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .h(px(21.0))
            .px(px(6.0))
            .rounded(px(2.5))
            .cursor_pointer()
            .flex()
            .items_center()
            .text_size(px(12.5))
            .text_color(color)
            .hover(|s| s.bg(theme.bg_hover))
            .on_click(on_click)
            .child(label)
    }

    /// Dedicated Graph Inspector sidebar (`214px`, independent from AI Chat).
    fn render_right_panel(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(214.0))
            .h_full()
            .bg(theme.bg_panel)
            .border_l_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .h(px(31.0))
                    .px(px(10.0))
                    .bg(theme.bg_panel)
                    .border_b_1()
                    .border_color(theme.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_secondary)
                            .child("Graph Inspector"),
                    )
                    .child(self.zed_icon_only_btn(
                        "close-right-panel",
                        IconKind::Close,
                        theme.text_muted,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.show_right_panel = false;
                            cx.notify();
                        }),
                    )),
            )
            .child(self.render_inspector_body(theme, cx))
    }

    /// Dedicated standalone AI Assistant sidebar (`316px`, opened via Sparkles in status bar).
    fn render_ai_sidebar(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(316.0))
            .h_full()
            .bg(theme.bg_panel)
            .border_l_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .child(self.render_chat_body(theme, cx))
    }

    /// Authentic Zed Agent Panel chat UI (matching Zed's thread + flush `#0f1114` composer).
    fn render_chat_body(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let agent_name = self
            .selected_agent()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "No Agent".to_string());
        let is_connected = self
            .acp_conn
            .as_ref()
            .map(|c| c.is_ready())
            .unwrap_or(false);
        let is_alive = self
            .acp_conn
            .as_ref()
            .map(|c| c.is_alive())
            .unwrap_or(false);
        let status_dot = if self.acp_streaming {
            theme.warning
        } else if is_connected {
            rgb(0x73c991)
        } else if is_alive {
            theme.accent
        } else {
            theme.text_muted
        };

        // Thread header bar (`31px`, matching center tab bar height)
        let thread_bar = div()
            .w_full()
            .h(px(31.0))
            .px(px(10.0))
            .bg(theme.bg_panel)
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .overflow_x_hidden()
                    .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(status_dot))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_secondary)
                            .child(if self.chat_messages.is_empty() {
                                format!("New {} Thread", agent_name)
                            } else {
                                self.acp_status.clone()
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(self.zed_icon_only_btn(
                        "chat-new-thread",
                        IconKind::Plus,
                        theme.text_muted,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.chat_messages.clear();
                            this.disconnect_acp();
                            cx.notify();
                        }),
                    ))
                    .child(self.zed_icon_only_btn(
                        "chat-close-sidebar",
                        IconKind::Close,
                        theme.text_muted,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.show_ai_panel = false;
                            this.active_input = ActiveInput::None;
                            this.disconnect_acp();
                            trim_working_set();
                            cx.notify();
                        }),
                    )),
            );

        // Thread surface (`#1c1e22` bg_panel, just like Zed's Agent Panel!)
        let mut msg_list = div()
            .id("chat-messages-scroll")
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(12.0))
            .py(px(10.0))
            .bg(theme.bg_panel)
            .flex()
            .flex_col()
            .gap(px(12.0));

        if self.chat_messages.is_empty() {
            let quick_prompts = [
                "What can I safely uninstall or delete to free up space?",
                "Find caches, temp files, and build artifacts I can clean.",
                "Summarize the biggest space hogs in this graph.",
            ];
            let mut chips = div().flex().flex_col().gap(px(5.0));
            for (idx, prompt_text) in quick_prompts.iter().enumerate() {
                let p_owned = (*prompt_text).to_string();
                chips = chips.child(
                    div()
                        .id(SharedString::from(format!("quick-prompt-{}", idx)))
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .bg(theme.bg_editor)
                        .border_1()
                        .border_color(theme.border_subtle)
                        .hover(|s| s.border_color(theme.border).text_color(theme.text_primary))
                        .text_size(px(12.0))
                        .text_color(theme.text_secondary)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.send_chat_prompt(p_owned.clone(), cx);
                        }))
                        .child(*prompt_text),
                );
            }

            msg_list = msg_list
                .child(
                    div()
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child("Ask about your disk usage"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text_muted)
                                .child(
                                    "Your scanned graph snapshot is attached automatically when Graph Context is active.",
                                ),
                        ),
                )
                .child(chips);
        } else {
            let last_idx = self.chat_messages.len().saturating_sub(1);
            for (i, msg) in self.chat_messages.iter().enumerate() {
                match msg.role {
                    ChatRole::User => {
                        // Zed dark `#0f1114` prompt box on `#1c1e22` panel
                        msg_list = msg_list.child(
                            div()
                                .w_full()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(4.0))
                                .bg(theme.bg_editor)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .text_size(px(12.5))
                                .text_color(theme.text_primary)
                                .child(msg.text.clone()),
                        );
                    }
                    ChatRole::Assistant => {
                        // Borderless flowing Zed prose with code block & bullet formatting
                        let is_last_streaming = self.acp_streaming && i == last_idx;
                        let body = self.render_markdown_message(
                            &msg.text,
                            is_last_streaming,
                            theme,
                        );
                        msg_list = msg_list.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(body),
                        );
                    }
                    ChatRole::System => {
                        // Uniform 1px border Zed-style error/notice card (matching rest of UI)
                        let (err_bg, err_border, err_text) = if theme.is_dark() {
                            (rgb(0x1f1618), rgb(0x462a2e), rgb(0xe08b92))
                        } else {
                            (rgb(0xfdf2f2), rgb(0xedc5c9), rgb(0xb93844))
                        };
                        msg_list = msg_list.child(
                            div()
                                .w_full()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(4.0))
                                .bg(err_bg)
                                .border_1()
                                .border_color(err_border)
                                .text_size(px(11.5))
                                .text_color(err_text)
                                .child(msg.text.clone()),
                        );
                    }
                }
            }

            // Zed-style muted `Thinking` row while waiting for first token
            let waiting_for_first_chunk = self.acp_streaming
                && self
                    .chat_messages
                    .last()
                    .map(|m| m.role != ChatRole::Assistant)
                    .unwrap_or(true);
            if waiting_for_first_chunk {
                let think_label = if !self.acp_thought_preview.is_empty() {
                    format!("Thinking · {}", self.acp_thought_preview.trim())
                } else {
                    "Thinking…".to_string()
                };
                msg_list = msg_list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .overflow_x_hidden()
                        .text_size(px(12.0))
                        .text_color(theme.text_muted)
                        .child(icon(IconKind::Sparkles, 13.0, theme.text_muted))
                        .child(think_label),
                );
            }
        }

        // Flush `#0f1114` Zed bottom composer (matching Screenshot 2!)
        let is_focused = self.active_input == ActiveInput::Chat;
        let composer = div()
            .w_full()
            .bg(theme.bg_editor)
            .border_t_1()
            .border_color(if is_focused {
                theme.border
            } else {
                theme.border_subtle
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .id("chat-input-box")
                    .w_full()
                    .min_h(px(58.0))
                    .max_h(px(120.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, window, cx| {
                            this.active_input = ActiveInput::Chat;
                            window.focus(&this.focus_handle);
                            cx.notify();
                        }),
                    )
                    .child(if self.chat_input.is_empty() {
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .child(if is_focused {
                                format!("Message {}… ▏", agent_name)
                            } else {
                                format!("Message {}: ask about your disk…", agent_name)
                            })
                    } else {
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_primary)
                            .child(if is_focused {
                                format!("{}▏", self.chat_input)
                            } else {
                                self.chat_input.clone()
                            })
                    }),
            )
            // Bottom 2-row Zed composer toolbar:
            // Row 1: Graph Context + Thinking/Effort dropdown + Connect
            .child(
                div()
                    .w_full()
                    .px(px(8.0))
                    .pb(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("chat-toggle-ctx")
                                    .h(px(21.0))
                                    .px(px(6.0))
                                    .rounded(px(3.0))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme.bg_hover))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_size(px(11.5))
                                    .text_color(if self.attach_graph_context {
                                        theme.accent
                                    } else {
                                        theme.text_muted
                                    })
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.attach_graph_context = !this.attach_graph_context;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(5.0))
                                            .h(px(5.0))
                                            .rounded_full()
                                            .bg(if self.attach_graph_context {
                                                theme.accent
                                            } else {
                                                theme.text_muted
                                            }),
                                    )
                                    .child("Graph"),
                            )
                            .when_some(self.acp_thinking_picker.clone(), |el, picker| {
                                let label = picker.current_label().to_string();
                                let is_open = self.open_dropdown == Some(DropdownKind::ChatThinking);
                                el.child(
                                    div()
                                        .relative()
                                        .child(
                                            div()
                                                .id("chat-thinking-trigger")
                                                .h(px(21.0))
                                                .px(px(6.0))
                                                .rounded(px(3.0))
                                                .cursor_pointer()
                                                .bg(if is_open {
                                                    theme.bg_hover
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .hover(|s| {
                                                    s.bg(theme.bg_hover)
                                                        .text_color(theme.text_primary)
                                                })
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .text_size(px(11.5))
                                                .text_color(theme.text_secondary)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.open_dropdown = if this.open_dropdown
                                                        == Some(DropdownKind::ChatThinking)
                                                    {
                                                        None
                                                    } else {
                                                        Some(DropdownKind::ChatThinking)
                                                    };
                                                    cx.notify();
                                                }))
                                                .child(icon(IconKind::Sparkles, 12.0, theme.accent))
                                                .child(format!("{} ▾", label)),
                                        )
                                        .when(is_open, |pop| {
                                            let mut menu = div()
                                                .min_w(px(140.0))
                                                .p(px(3.0))
                                                .rounded(px(4.0))
                                                .bg(theme.bg_panel)
                                                .border_1()
                                                .border_color(theme.border)
                                                .shadow_lg()
                                                .flex()
                                                .flex_col()
                                                .gap(px(1.0))
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                });
                                            for (i, opt) in picker.options.iter().enumerate() {
                                                let selected = opt.value == picker.current_value;
                                                let cid = picker.config_id.clone();
                                                let val = opt.value.clone();
                                                menu = menu.child(self.dropdown_option(
                                                    SharedString::from(format!("dd-think-{}", i)),
                                                    &opt.label,
                                                    selected,
                                                    theme,
                                                    cx.listener(move |this, _ev, _window, cx| {
                                                        if let Some(conn) = &this.acp_conn {
                                                            let _ = conn.set_config_value(
                                                                &cid, &val, false,
                                                            );
                                                        }
                                                        if let Some(p) =
                                                            &mut this.acp_thinking_picker
                                                        {
                                                            p.current_value = val.clone();
                                                        }
                                                        this.open_dropdown = None;
                                                        cx.notify();
                                                    }),
                                                ));
                                            }
                                            pop.child(deferred(
                                                div()
                                                    .absolute()
                                                    .bottom(px(25.0))
                                                    .left_0()
                                                    .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                                    .child(menu),
                                            ))
                                        }),
                                )
                            }),
                    )
                    .child(if !is_alive {
                        div()
                            .id("chat-connect-inline")
                            .h(px(20.0))
                            .px(px(6.0))
                            .rounded(px(3.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .text_color(theme.text_muted)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.connect_acp(cx);
                            }))
                            .child("Connect")
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }),
            )
            // Row 2: Agent dropdown + Model dropdown + Send button
            .child(
                div()
                    .w_full()
                    .px(px(8.0))
                    .pb(px(7.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .overflow_x_hidden()
                            .child(
                                div()
                                    .relative()
                                    .child(
                                        div()
                                            .id("chat-cycle-agent")
                                            .h(px(21.0))
                                            .px(px(6.0))
                                            .rounded(px(3.0))
                                            .cursor_pointer()
                                            .bg(if self.open_dropdown == Some(DropdownKind::ChatAgent) {
                                                theme.bg_hover
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .hover(|s| {
                                                s.bg(theme.bg_hover).text_color(theme.text_primary)
                                            })
                                            .flex()
                                            .items_center()
                                            .text_size(px(11.5))
                                            .text_color(theme.text_secondary)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.open_dropdown = if this.open_dropdown
                                                    == Some(DropdownKind::ChatAgent)
                                                {
                                                    None
                                                } else {
                                                    Some(DropdownKind::ChatAgent)
                                                };
                                                cx.notify();
                                            }))
                                            .child(format!("{} ▾", agent_name)),
                                    )
                                    .when(self.open_dropdown == Some(DropdownKind::ChatAgent), |el| {
                                        let mut items = div()
                                            .w(px(210.0))
                                            .p(px(3.0))
                                            .rounded(px(4.0))
                                            .bg(theme.bg_panel)
                                            .border_1()
                                            .border_color(theme.border)
                                            .shadow_lg()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.0))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            });
                                        for (i, ag) in self.acp_profiles.iter().enumerate() {
                                            let selected = i == self.selected_agent_idx;
                                            items = items.child(
                                                div()
                                                    .id(SharedString::from(format!("dd-agent-{}", i)))
                                                    .h(px(24.0))
                                                    .px(px(8.0))
                                                    .rounded(px(3.0))
                                                    .cursor_pointer()
                                                    .bg(if selected {
                                                        theme.bg_selected
                                                    } else {
                                                        rgba(0x00000000)
                                                    })
                                                    .hover(|s| s.bg(theme.bg_hover))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(6.0))
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            if this.selected_agent_idx != i {
                                                                this.disconnect_acp();
                                                                this.selected_agent_idx = i;
                                                                this.connect_acp(cx);
                                                            }
                                                            this.open_dropdown = None;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .text_color(theme.text_primary)
                                                            .child(ag.name.clone()),
                                                    )
                                                    .when(selected, |row| {
                                                        row.child(icon(
                                                            IconKind::Check,
                                                            13.0,
                                                            theme.accent,
                                                        ))
                                                    }),
                                            );
                                        }
                                        items = items
                                            .child(div().h(px(1.0)).my(px(2.0)).bg(theme.border_subtle))
                                            .child(
                                                div()
                                                    .id("dd-agent-manage")
                                                    .h(px(24.0))
                                                    .px(px(8.0))
                                                    .rounded(px(3.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(theme.bg_hover))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.open_dropdown = None;
                                                            this.show_settings = true;
                                                            this.settings_category =
                                                                SettingsCategory::Ai;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(icon(
                                                        IconKind::Settings,
                                                        13.0,
                                                        theme.text_muted,
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.5))
                                                            .text_color(theme.text_secondary)
                                                            .child("Manage ACP Agents…"),
                                                    ),
                                            );
                                        el.child(deferred(
                                            div()
                                                .absolute()
                                                .bottom(px(25.0))
                                                .left_0()
                                                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                                .child(items),
                                        ))
                                    }),
                            )
                            .when_some(self.acp_model_picker.clone(), |el, picker| {
                                let label = picker.current_label().to_string();
                                let is_open = self.open_dropdown == Some(DropdownKind::ChatModel);
                                el.child(
                                    div()
                                        .relative()
                                        .child(
                                            div()
                                                .id("chat-model-trigger")
                                                .h(px(21.0))
                                                .px(px(6.0))
                                                .rounded(px(3.0))
                                                .cursor_pointer()
                                                .bg(if is_open {
                                                    theme.bg_hover
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .hover(|s| {
                                                    s.bg(theme.bg_hover)
                                                        .text_color(theme.text_primary)
                                                })
                                                .flex()
                                                .items_center()
                                                .text_size(px(11.5))
                                                .text_color(theme.text_muted)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.open_dropdown = if this.open_dropdown
                                                        == Some(DropdownKind::ChatModel)
                                                    {
                                                        None
                                                    } else {
                                                        Some(DropdownKind::ChatModel)
                                                    };
                                                    cx.notify();
                                                }))
                                                .child(format!("{} ▾", label)),
                                        )
                                        .when(is_open, |pop| {
                                            let mut menu = div()
                                                .id("dd-model-scroll")
                                                .min_w(px(196.0))
                                                .max_h(px(260.0))
                                                .overflow_y_scroll()
                                                .p(px(3.0))
                                                .rounded(px(4.0))
                                                .bg(theme.bg_panel)
                                                .border_1()
                                                .border_color(theme.border)
                                                .shadow_lg()
                                                .flex()
                                                .flex_col()
                                                .gap(px(1.0))
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                });
                                            for (i, opt) in picker.options.iter().enumerate() {
                                                let selected = opt.value == picker.current_value;
                                                let cid = picker.config_id.clone();
                                                let legacy = picker.is_legacy_model;
                                                let val = opt.value.clone();
                                                menu = menu.child(self.dropdown_option(
                                                    SharedString::from(format!("dd-model-{}", i)),
                                                    &opt.label,
                                                    selected,
                                                    theme,
                                                    cx.listener(move |this, _ev, _window, cx| {
                                                        if let Some(conn) = &this.acp_conn {
                                                            let _ = conn.set_config_value(
                                                                &cid, &val, legacy,
                                                            );
                                                        }
                                                        if let Some(p) = &mut this.acp_model_picker
                                                        {
                                                            p.current_value = val.clone();
                                                        }
                                                        this.open_dropdown = None;
                                                        cx.notify();
                                                    }),
                                                ));
                                            }
                                            pop.child(deferred(
                                                div()
                                                    .absolute()
                                                    .bottom(px(25.0))
                                                    .right_0()
                                                    .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                                    .child(menu),
                                            ))
                                        }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("chat-send-btn")
                            .w(px(26.0))
                            .h(px(22.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(theme.border)
                            .hover(|s| s.bg(theme.bg_hover))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let msg = std::mem::take(&mut this.chat_input);
                                this.send_chat_prompt(msg, cx);
                            }))
                            .child(icon(IconKind::Send, 13.5, theme.text_primary)),
                    ),
            );

        div()
            .flex_1()
            .w_full()
            .min_h_0()
            .flex()
            .flex_col()
            .child(thread_bar)
            .child(msg_list)
            .child(composer)
    }

    /// Lightweight Zed-style Markdown block renderer for assistant messages (prose, bullets, code fences).
    fn render_markdown_message(
        &self,
        text: &str,
        streaming: bool,
        theme: &ZedTheme,
    ) -> impl IntoElement {
        let mut blocks = div().flex().flex_col().gap(px(5.0));
        let mut in_code = false;
        let mut code_buf = String::new();
        let mut para_buf = String::new();

        let flush_para = |buf: &mut String, out: Div, theme: &ZedTheme| -> Div {
            if buf.is_empty() {
                return out;
            }
            let s = std::mem::take(buf);
            out.child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_primary)
                    .child(s),
            )
        };

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                blocks = flush_para(&mut para_buf, blocks, theme);
                if in_code {
                    let code = std::mem::take(&mut code_buf);
                    blocks = blocks.child(
                        div()
                            .w_full()
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(4.0))
                            .bg(theme.bg_editor)
                            .border_1()
                            .border_color(theme.border_subtle)
                            .text_size(px(11.5))
                            .text_color(theme.text_secondary)
                            .child(code),
                    );
                    in_code = false;
                } else {
                    in_code = true;
                }
                continue;
            }

            if in_code {
                if !code_buf.is_empty() {
                    code_buf.push('\n');
                }
                code_buf.push_str(line);
                continue;
            }

            if trimmed.is_empty() {
                blocks = flush_para(&mut para_buf, blocks, theme);
            } else if let Some(rest) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                blocks = flush_para(&mut para_buf, blocks, theme);
                blocks = blocks.child(
                    div()
                        .pl(px(6.0))
                        .flex()
                        .items_start()
                        .gap(px(6.0))
                        .text_size(px(12.5))
                        .text_color(theme.text_primary)
                        .child(div().text_color(theme.text_muted).child("•"))
                        .child(div().flex_1().child(rest.to_string())),
                );
            } else if let Some(heading) = trimmed.strip_prefix("### ").or_else(|| trimmed.strip_prefix("## ")) {
                blocks = flush_para(&mut para_buf, blocks, theme);
                blocks = blocks.child(
                    div()
                        .pt(px(2.0))
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(heading.to_string()),
                );
            } else {
                if !para_buf.is_empty() {
                    para_buf.push('\n');
                }
                para_buf.push_str(line);
            }
        }

        if in_code && !code_buf.is_empty() {
            blocks = blocks.child(
                div()
                    .w_full()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_editor)
                    .border_1()
                    .border_color(theme.border_subtle)
                    .text_size(px(11.5))
                    .text_color(theme.text_secondary)
                    .child(code_buf),
            );
        }
        if streaming {
            para_buf.push_str(" ▍");
        }
        blocks = flush_para(&mut para_buf, blocks, theme);
        blocks
    }

    fn render_inspector_body(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.sunburst_cfg;

        let mut palette_row = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .px(px(8.0))
            .py(px(5.0));
        for style in ColorStyle::ALL {
            let active = self.color_style == style;
            palette_row = palette_row.child(
                div()
                    .id(SharedString::from(format!("color-{}", style.label())))
                    .flex_1()
                    .h(px(19.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.5))
                    .border_1()
                    .border_color(if active {
                        theme.accent
                    } else {
                        theme.border_subtle
                    })
                    .bg(if active {
                        theme.accent_bg
                    } else {
                        theme.bg_editor
                    })
                    .text_color(if active {
                        theme.accent
                    } else {
                        theme.text_muted
                    })
                    .hover(|s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.color_style = style;
                        cx.notify();
                    }))
                    .child(style.label()),
            );
        }

        div()
            .id("right-options-panel")
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            // Options section
            .child(
                div()
                    .py(px(3.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(21.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.5))
                            .child(div().text_color(theme.text_secondary).child("Draw depth"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .id("depth-dec")
                                            .w(px(17.0))
                                            .h(px(17.0))
                                            .rounded(px(2.0))
                                            .cursor_pointer()
                                            .bg(theme.bg_elevated)
                                            .border_1()
                                            .border_color(theme.border)
                                            .hover(|s| s.bg(theme.bg_hover))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.0))
                                            .text_color(theme.text_primary)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                if this.sunburst_cfg.draw_depth > 2 {
                                                    this.sunburst_cfg.draw_depth -= 1;
                                                    cx.notify();
                                                }
                                            }))
                                            .child(icon(IconKind::Minus, 14.0, theme.text_primary)),
                                    )
                                    .child(
                                        div()
                                            .w(px(18.0))
                                            .text_center()
                                            .text_size(px(12.0))
                                            .text_color(theme.text_primary)
                                            .child(cfg.draw_depth.to_string()),
                                    )
                                    .child(
                                        div()
                                            .id("depth-inc")
                                            .w(px(17.0))
                                            .h(px(17.0))
                                            .rounded(px(2.0))
                                            .cursor_pointer()
                                            .bg(theme.bg_elevated)
                                            .border_1()
                                            .border_color(theme.border)
                                            .hover(|s| s.bg(theme.bg_hover))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                if this.sunburst_cfg.draw_depth < 10 {
                                                    this.sunburst_cfg.draw_depth += 1;
                                                    cx.notify();
                                                }
                                            }))
                                            .child(icon(IconKind::Plus, 14.0, theme.text_primary)),
                                    ),
                            ),
                    )
                    .child(self.checkbox_row(
                        "opt-autoexpand",
                        "Auto-expand branches",
                        cfg.auto_expand,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.sunburst_cfg.auto_expand = !this.sunburst_cfg.auto_expand;
                            cx.notify();
                        }),
                    ))
                    .child(self.checkbox_row(
                        "opt-dotted",
                        "Dotted outer arcs",
                        cfg.show_dotted_arcs,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.sunburst_cfg.show_dotted_arcs =
                                !this.sunburst_cfg.show_dotted_arcs;
                            cx.notify();
                        }),
                    ))
                    .child(self.checkbox_row(
                        "opt-freespace",
                        "Show free space",
                        cfg.show_free_space,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.sunburst_cfg.show_free_space = !this.sunburst_cfg.show_free_space;
                            cx.notify();
                        }),
                    ))
                    .child(self.checkbox_row(
                        "opt-labels",
                        "Show labels",
                        cfg.show_labels,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.sunburst_cfg.show_labels = !this.sunburst_cfg.show_labels;
                            cx.notify();
                        }),
                    ))
                    .child(self.checkbox_row(
                        "opt-reparse",
                        "Ignore symlinks",
                        self.scanner_cfg.ignore_reparse_points,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.scanner_cfg.ignore_reparse_points =
                                !this.scanner_cfg.ignore_reparse_points;
                            this.persist_scanner_config();
                            cx.notify();
                        }),
                    )),
            )
            .child(self.panel_header("PALETTE", theme))
            .child(palette_row)
            .child(self.panel_header("CONTROLS", theme))
            .child(
                div()
                    .px(px(8.0))
                    .py(px(5.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .text_size(px(11.5))
                    .text_color(theme.text_muted)
                    .child("Click · Zoom into folder")
                    .child("Drag · Pan graph freely")
                    .child("Scroll · Zoom at cursor")
                    .child("Middle-click · Reset view")
                    .child("Right-click · Folder actions"),
            )
    }

    fn panel_header(&self, title: &'static str, theme: &ZedTheme) -> impl IntoElement {
        div()
            .w_full()
            .h(px(20.0))
            .px(px(8.0))
            .border_t_1()
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text_muted)
            .child(title)
    }

    fn checkbox_row(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .h(px(21.0))
            .px(px(8.0))
            .cursor_pointer()
            .hover(|s| s.bg(theme.bg_hover))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(12.5))
            .on_click(on_click)
            .child(div().text_color(theme.text_secondary).child(label))
            .child(
                div()
                    .w(px(15.0))
                    .h(px(15.0))
                    .rounded(px(2.5))
                    .border_1()
                    .border_color(if checked { theme.accent } else { theme.border })
                    .bg(if checked {
                        theme.accent_bg
                    } else {
                        theme.bg_editor
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(checked, |el| el.child(icon(IconKind::Check, 13.0, theme.accent))),
            )
    }

    /// Ultra-slim 22px Zed status bar with dock toggles at left & right edges.
    fn render_status_bar(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let left_text = if let Some(h) = &self.hovered {
            if h.is_free_space {
                format!("Free Space  {}", format_bytes(h.size))
            } else if let Some(nid) = h.node_id {
                if let Some(tree) = &self.tree {
                    format!(
                        "{}  ({})",
                        tree.full_path(nid).display(),
                        format_bytes(h.size)
                    )
                } else {
                    h.label.clone()
                }
            } else {
                h.label.clone()
            }
        } else if let Some(notice) = &self.status_notice {
            notice.clone()
        } else if let Some(tree) = &self.tree {
            tree.full_path(self.focus_id).display().to_string()
        } else {
            if cfg!(windows) {
                "Ready · Win32 FindFirstFileExW (LARGE_FETCH)".to_string()
            } else {
                "Ready · Parallel filesystem scanner".to_string()
            }
        };

        let right_text = if let Some(tree) = &self.tree {
            if let Some(root) = tree.root() {
                if tree.access_denied_count > 0 {
                    format!(
                        "{} · {} files · {} dirs · {} skipped · {:.2}s",
                        format_bytes(root.total_size),
                        format_count(root.file_count as u64),
                        format_count(root.dir_count as u64),
                        format_count(tree.access_denied_count as u64),
                        tree.scan_duration_secs
                    )
                } else {
                    format!(
                        "{} · {} files · {} dirs · {:.2}s",
                        format_bytes(root.total_size),
                        format_count(root.file_count as u64),
                        format_count(root.dir_count as u64),
                        tree.scan_duration_secs
                    )
                }
            } else {
                String::new()
            }
        } else {
            format!("{} drives", self.drives.len())
        };

        div()
            .w_full()
            .h(px(32.0))
            .px(px(6.0))
            .pt(px(1.0))
            .pb(px(4.0))
            .bg(theme.bg_panel)
            .border_t_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .text_size(px(12.0))
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .overflow_x_hidden()
                    .child(self.zed_icon_only_btn(
                        "toggle-left-dock",
                        IconKind::PanelLeft {
                            open: self.show_left_panel,
                        },
                        if self.show_left_panel {
                            theme.text_secondary
                        } else {
                            theme.text_muted
                        },
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.show_left_panel = !this.show_left_panel;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .overflow_x_hidden()
                            .child(left_text),
                    ),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().text_color(theme.text_muted).child(right_text))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(self.zed_icon_only_btn(
                                "status-settings",
                                IconKind::Settings,
                                if self.show_settings {
                                    theme.accent
                                } else {
                                    theme.text_muted
                                },
                                theme,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.show_settings = !this.show_settings;
                                    this.context_menu = None;
                                    cx.notify();
                                }),
                            ))
                            .when(self.ai_enabled, |el| {
                                el.child(self.zed_icon_only_btn(
                                    "status-ai-chat",
                                    IconKind::Sparkles,
                                    if self.show_ai_panel {
                                        theme.accent
                                    } else {
                                        theme.text_muted
                                    },
                                    theme,
                                    cx.listener(|this, _ev, window, cx| {
                                        this.show_ai_panel = !this.show_ai_panel;
                                        if this.show_ai_panel {
                                            this.active_input = ActiveInput::Chat;
                                            window.focus(&this.focus_handle);
                                            // Auto-connect ACP agent so live models & thinking options populate immediately
                                            let alive = this
                                                .acp_conn
                                                .as_ref()
                                                .map(|c| c.is_alive())
                                                .unwrap_or(false);
                                            if !alive {
                                                this.connect_acp(cx);
                                            }
                                        } else {
                                            if this.active_input == ActiveInput::Chat {
                                                this.active_input = ActiveInput::None;
                                            }
                                            this.disconnect_acp();
                                            trim_working_set();
                                        }
                                        cx.notify();
                                    }),
                                ))
                            })
                            .child(self.zed_icon_only_btn(
                                "toggle-right-dock",
                                IconKind::PanelRight {
                                    open: self.show_right_panel,
                                },
                                if self.show_right_panel {
                                    theme.text_secondary
                                } else {
                                    theme.text_muted
                                },
                                theme,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.show_right_panel = !this.show_right_panel;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
    }
    /// Floating Zed-style Settings modal window (matching the Zed Settings screenshot).
    fn render_settings_modal(&self, theme: &ZedTheme, cx: &mut Context<Self>) -> impl IntoElement {
        let cat = self.settings_category;

        // Left sidebar category navigation
        let mut nav_items = div().flex().flex_col().gap(px(1.0)).px(px(6.0)).py(px(6.0));
        for c in SettingsCategory::ALL {
            let active = c == cat;
            nav_items = nav_items.child(
                div()
                    .id(SharedString::from(format!("settings-cat-{}", c.label())))
                    .h(px(27.0))
                    .px(px(8.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .bg(if active {
                        theme.bg_selected
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(|s| {
                        if active {
                            s
                        } else {
                            s.bg(theme.bg_hover)
                        }
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.settings_category = c;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(if active {
                                theme.text_primary
                            } else {
                                theme.text_muted
                            })
                            .child("›"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active {
                                theme.text_primary
                            } else {
                                theme.text_secondary
                            })
                            .child(c.label()),
                    ),
            );
        }

        // Right pane content for active category
        let mut rows = div().flex().flex_col();
        match cat {
            SettingsCategory::General => {
                let mut mode_menu = Vec::with_capacity(ChartMode::ALL.len());
                for m in ChartMode::ALL {
                    let selected = self.chart_mode == m;
                    mode_menu.push(self.dropdown_option(
                        SharedString::from(format!("dd-mode-{}", m.label())),
                        m.label(),
                        selected,
                        theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.chart_mode = m;
                            this.clear_chart_caches();
                            this.reset_view();
                            this.open_dropdown = None;
                            cx.notify();
                        }),
                    ));
                }
                rows = rows
                    .child(self.settings_row(
                        "Default Visualization",
                        "Chart mode used to display disk usage breakdown.",
                        theme,
                        self.zed_select_dropdown(
                            "set-chart-mode",
                            DropdownKind::ChartMode,
                            self.chart_mode.label(),
                            mode_menu,
                            theme,
                            cx,
                        ),
                    ))
                    .child(self.settings_row(
                        "Show Left Dock Panel",
                        "Display the Drives & Folders dock on the left side of the window.",
                        theme,
                        self.zed_switch(
                            "set-left-panel",
                            self.show_left_panel,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.show_left_panel = !this.show_left_panel;
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Show Right Inspector Panel",
                        "Display the quick Graph Inspector panel on the right side.",
                        theme,
                        self.zed_switch(
                            "set-right-panel",
                            self.show_right_panel,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.show_right_panel = !this.show_right_panel;
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Show Drive Free Space",
                        "Include an unallocated Free Space slice when viewing a drive root.",
                        theme,
                        self.zed_switch(
                            "set-free-space",
                            self.sunburst_cfg.show_free_space,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.sunburst_cfg.show_free_space =
                                    !this.sunburst_cfg.show_free_space;
                                cx.notify();
                            }),
                        ),
                    ));
            }
            SettingsCategory::Appearance => {
                let mut theme_menu = Vec::with_capacity(ThemeMode::ALL.len());
                for m in ThemeMode::ALL {
                    theme_menu.push(self.dropdown_option(
                        SharedString::from(format!("dd-theme-{}", m.label())),
                        m.label(),
                        self.theme_mode == m,
                        theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.theme_mode = m;
                            this.open_dropdown = None;
                            cx.notify();
                        }),
                    ));
                }

                let mut palette_menu = Vec::with_capacity(ColorStyle::ALL.len());
                for style in ColorStyle::ALL {
                    palette_menu.push(self.dropdown_option(
                        SharedString::from(format!("dd-pal-{}", style.label())),
                        style.label(),
                        self.color_style == style,
                        theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.color_style = style;
                            this.open_dropdown = None;
                            cx.notify();
                        }),
                    ));
                }

                let mut font_menu = Vec::with_capacity(FONT_PRESETS.len());
                for &f in &FONT_PRESETS {
                    font_menu.push(self.dropdown_option(
                        SharedString::from(format!("dd-font-{}", f)),
                        f,
                        self.ui_font == f,
                        theme,
                        cx.listener(move |this, _ev, _window, cx| {
                            this.ui_font = f.to_string();
                            this.open_dropdown = None;
                            cx.notify();
                        }),
                    ));
                }

                rows = rows
                    .child(self.settings_row(
                        "Theme",
                        "Choose from 20 built-in dark & light developer themes.",
                        theme,
                        self.zed_select_dropdown(
                            "set-theme",
                            DropdownKind::Theme,
                            self.theme_mode.label(),
                            theme_menu,
                            theme,
                            cx,
                        ),
                    ))
                    .child(self.settings_row(
                        "UI Font Family",
                        "Default is embedded IBM Plex Sans; switch to any preset or installed system font.",
                        theme,
                        self.zed_select_dropdown(
                            "set-font",
                            DropdownKind::FontFamily,
                            &self.ui_font,
                            font_menu,
                            theme,
                            cx,
                        ),
                    ))
                    .child(self.settings_row(
                        "Custom System Font",
                        "Type any font name installed on your system (e.g. JetBrains Mono, Roboto) and click Apply.",
                        theme,
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().w(px(140.0)).child(self.settings_text_field(
                                "draft-custom-font",
                                "Font name…",
                                &self.draft_custom_font,
                                self.active_input == ActiveInput::CustomFont,
                                theme,
                                cx.listener(|this, _ev, window, cx| {
                                    this.active_input = ActiveInput::CustomFont;
                                    window.focus(&this.focus_handle);
                                    cx.notify();
                                }),
                            )))
                            .child(self.zed_button(
                                "apply-custom-font",
                                "Apply",
                                theme,
                                cx.listener(|this, _ev, _window, cx| {
                                    let f = this.draft_custom_font.trim().to_string();
                                    if !f.is_empty() {
                                        this.ui_font = f;
                                        this.draft_custom_font.clear();
                                        cx.notify();
                                    }
                                }),
                            )),
                    ))
                    .child(self.settings_row(
                        "Color Palette",
                        "Color scheme applied to Sunburst sectors, Treemap tiles, and Icicle bars.",
                        theme,
                        self.zed_select_dropdown(
                            "set-palette",
                            DropdownKind::Palette,
                            self.color_style.label(),
                            palette_menu,
                            theme,
                            cx,
                        ),
                    ))
                    .child(self.settings_row(
                        "Show Sector Labels",
                        "Render directory names and sizes inside sectors large enough to fit text.",
                        theme,
                        self.zed_switch(
                            "set-labels",
                            self.sunburst_cfg.show_labels,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.sunburst_cfg.show_labels = !this.sunburst_cfg.show_labels;
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Dotted Outer Arcs",
                        "Draw HDGraph-style dotted arcs when a sector has deeper hidden folders.",
                        theme,
                        self.zed_switch(
                            "set-dotted",
                            self.sunburst_cfg.show_dotted_arcs,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.sunburst_cfg.show_dotted_arcs =
                                    !this.sunburst_cfg.show_dotted_arcs;
                                cx.notify();
                            }),
                        ),
                    ));
            }
            SettingsCategory::Graph => {
                rows = rows
                    .child(self.settings_row(
                        "Draw Depth",
                        "Number of concentric rings in Sunburst or hierarchy rows in Icicle (2–10).",
                        theme,
                        self.zed_stepper(
                            "set-depth-dec",
                            "set-depth-inc",
                            self.sunburst_cfg.draw_depth.to_string(),
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                if this.sunburst_cfg.draw_depth > 2 {
                                    this.sunburst_cfg.draw_depth -= 1;
                                    cx.notify();
                                }
                            }),
                            cx.listener(|this, _ev, _window, cx| {
                                if this.sunburst_cfg.draw_depth < 10 {
                                    this.sunburst_cfg.draw_depth += 1;
                                    cx.notify();
                                }
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Auto-Expand Large Branches",
                        "Extend prominent directories beyond Draw Depth like classic HDGraph.",
                        theme,
                        self.zed_switch(
                            "set-autoexpand",
                            self.sunburst_cfg.auto_expand,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.sunburst_cfg.auto_expand = !this.sunburst_cfg.auto_expand;
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Viewport Pan & Zoom",
                        "Reset current canvas pan offset and zoom level back to 100% centered.",
                        theme,
                        self.zed_button(
                            "set-reset-viewport",
                            "Reset View",
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.reset_view();
                                cx.notify();
                            }),
                        ),
                    ));
            }
            SettingsCategory::Scanner => {
                rows = rows
                    .child(self.settings_row(
                        "Ignore Symlinks & Junctions",
                        "Skip symlinks and Win32 reparse points to prevent infinite loops and double counting.",
                        theme,
                        self.zed_switch(
                            "set-reparse",
                            self.scanner_cfg.ignore_reparse_points,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.scanner_cfg.ignore_reparse_points =
                                    !this.scanner_cfg.ignore_reparse_points;
                                this.persist_scanner_config();
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Stay on Same Filesystem",
                        "Skip kernel pseudo-filesystems (/proc, /sys, /dev) and separate mounted volumes on Linux & macOS.",
                        theme,
                        self.zed_switch(
                            "set-same-fs",
                            self.scanner_cfg.stay_on_same_filesystem,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.scanner_cfg.stay_on_same_filesystem =
                                    !this.scanner_cfg.stay_on_same_filesystem;
                                this.persist_scanner_config();
                                cx.notify();
                            }),
                        ),
                    ));

                #[cfg(unix)]
                {
                    rows = rows.child(self.settings_row(
                        "Use Apparent File Size",
                        "Measure logical st_size instead of allocated disk blocks (off keeps sparse files like Docker.raw accurate).",
                        theme,
                        self.zed_switch(
                            "set-apparent-size",
                            self.scanner_cfg.use_apparent_size,
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                this.scanner_cfg.use_apparent_size =
                                    !this.scanner_cfg.use_apparent_size;
                                this.persist_scanner_config();
                                cx.notify();
                            }),
                        ),
                    ));
                }

                rows = rows
                    .child(self.settings_row(
                        "Max Stored Tree Depth",
                        "Deeper folders are still scanned for exact totals but rolled up to save RAM (4–12).",
                        theme,
                        self.zed_stepper(
                            "set-store-depth-dec",
                            "set-store-depth-inc",
                            self.scanner_cfg.max_store_depth.to_string(),
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                if this.scanner_cfg.max_store_depth > 4 {
                                    this.scanner_cfg.max_store_depth -= 1;
                                    this.persist_scanner_config();
                                    cx.notify();
                                }
                            }),
                            cx.listener(|this, _ev, _window, cx| {
                                if this.scanner_cfg.max_store_depth < 12 {
                                    this.scanner_cfg.max_store_depth += 1;
                                    this.persist_scanner_config();
                                    cx.notify();
                                }
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Parallel Worker Threads",
                        "Number of parallel directory scanner threads used during scanning (1–16).",
                        theme,
                        self.zed_stepper(
                            "set-threads-dec",
                            "set-threads-inc",
                            self.scanner_cfg.thread_count.to_string(),
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                if this.scanner_cfg.thread_count > 1 {
                                    this.scanner_cfg.thread_count -= 1;
                                    this.persist_scanner_config();
                                    cx.notify();
                                }
                            }),
                            cx.listener(|this, _ev, _window, cx| {
                                if this.scanner_cfg.thread_count < 16 {
                                    this.scanner_cfg.thread_count += 1;
                                    this.persist_scanner_config();
                                    cx.notify();
                                }
                            }),
                        ),
                    ))
                    .child(self.settings_row(
                        "Working Set Memory",
                        "Ask Windows to release unused heap pages from this process immediately.",
                        theme,
                        self.zed_button(
                            "set-trim-ram",
                            "Trim RAM Now",
                            theme,
                            cx.listener(|this, _ev, _window, cx| {
                                trim_working_set();
                                this.status_notice = Some("Trimmed process working set".to_string());
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(
                        div()
                            .w_full()
                            .pt(px(14.0))
                            .pb(px(4.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .child("Folder Ignore Presets"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_muted)
                                    .child("Enable presets to skip common caches, dependencies, or container data during scans."),
                            ),
                    );

                for preset in IgnorePreset::ALL {
                    let enabled = self.scanner_cfg.enabled_presets.contains(&preset);
                    rows = rows.child(self.settings_row(
                        preset.label(),
                        preset.description(),
                        theme,
                        self.zed_switch(
                            preset.id(),
                            enabled,
                            theme,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.toggle_ignore_preset(preset, cx);
                            }),
                        ),
                    ));
                }

                // Custom Ignored Folders section
                let mut custom_list = div()
                    .w_full()
                    .pt(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .child("Custom Ignored Folders"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_muted)
                                    .child("Add a folder name (e.g. backups) or full path, browse for a folder, or right-click any folder in a chart."),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().flex_1().child(self.settings_text_field(
                                "draft-ignore-folder",
                                "Folder name or full path…",
                                &self.draft_ignore_folder,
                                self.active_input == ActiveInput::CustomIgnore,
                                theme,
                                cx.listener(|this, _ev, window, cx| {
                                    this.active_input = ActiveInput::CustomIgnore;
                                    window.focus(&this.focus_handle);
                                    cx.notify();
                                }),
                            )))
                            .child(
                                div()
                                    .id("btn-add-custom-ignore")
                                    .h(px(24.0))
                                    .px(px(10.0))
                                    .rounded(px(3.0))
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.add_custom_ignore_from_draft(cx);
                                    }))
                                    .child("Add"),
                            )
                            .child(self.zed_button(
                                "btn-browse-custom-ignore",
                                "Browse…",
                                theme,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.pick_custom_ignore_folder(cx);
                                }),
                            )),
                    );

                if self.scanner_cfg.custom_ignores.is_empty() {
                    custom_list = custom_list.child(
                        div()
                            .py(px(6.0))
                            .text_size(px(12.0))
                            .text_color(theme.text_muted)
                            .child("No custom ignored folders yet."),
                    );
                } else {
                    for (idx, entry) in self.scanner_cfg.custom_ignores.iter().enumerate() {
                        let kind_tag = if is_path_like_ignore(entry) {
                            "Path"
                        } else {
                            "Name"
                        };
                        custom_list = custom_list.child(
                            div()
                                .w_full()
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(3.0))
                                .bg(theme.bg_panel)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .overflow_x_hidden()
                                        .child(
                                            div()
                                                .px(px(5.0))
                                                .py(px(1.0))
                                                .rounded(px(2.5))
                                                .bg(theme.bg_elevated)
                                                .border_1()
                                                .border_color(theme.border_subtle)
                                                .text_size(px(10.5))
                                                .text_color(theme.text_muted)
                                                .child(kind_tag),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(theme.text_primary)
                                                .child(entry.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("del-ignore-{}", idx)))
                                        .h(px(18.0))
                                        .px(px(6.0))
                                        .rounded(px(3.0))
                                        .cursor_pointer()
                                        .bg(theme.bg_elevated)
                                        .border_1()
                                        .border_color(theme.border)
                                        .hover(|s| {
                                            s.bg(theme.danger).text_color(rgb(0xffffff))
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.5))
                                        .text_color(theme.danger)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.remove_custom_ignore(idx, cx);
                                        }))
                                        .child("Remove"),
                                ),
                        );
                    }
                }

                rows = rows.child(custom_list);
            }
            SettingsCategory::Ai => {
                // Master enable switch (AI is OFF by default!)
                rows = rows.child(self.settings_row(
                    "Enable AI Assistant (ACP)",
                    "Show the AI Chat sidebar toggle in the bottom bar and allow connecting ACP agents.",
                    theme,
                    self.zed_switch(
                        "set-ai-enabled",
                        self.ai_enabled,
                        theme,
                        cx.listener(|this, _ev, _window, cx| {
                            this.ai_enabled = !this.ai_enabled;
                            if !this.ai_enabled {
                                this.show_ai_panel = false;
                                this.disconnect_acp();
                            }
                            cx.notify();
                        }),
                    ),
                ));

                // Configured ACP agents list
                for (i, agent) in self.acp_profiles.iter().enumerate() {
                    let is_active = i == self.selected_agent_idx;
                    let cmd_preview = if agent.args.is_empty() {
                        agent.command.clone()
                    } else {
                        format!("{} {}", agent.command, agent.args.join(" "))
                    };
                    rows = rows.child(
                        div()
                            .w_full()
                            .py(px(8.0))
                            .border_b_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.text_primary)
                                                    .child(agent.name.clone()),
                                            )
                                            .when(is_active, |el| {
                                                el.child(
                                                    div()
                                                        .px(px(5.0))
                                                        .py(px(1.0))
                                                        .rounded(px(3.0))
                                                        .bg(theme.accent_bg)
                                                        .text_size(px(11.0))
                                                        .text_color(theme.accent)
                                                        .child("Active"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(theme.text_muted)
                                            .child(cmd_preview),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .when(!is_active, |el| {
                                        el.child(self.zed_button(
                                            match i {
                                                0 => "sel-ag-0",
                                                1 => "sel-ag-1",
                                                2 => "sel-ag-2",
                                                3 => "sel-ag-3",
                                                4 => "sel-ag-4",
                                                5 => "sel-ag-5",
                                                _ => "sel-ag-n",
                                            },
                                            "Select",
                                            theme,
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.disconnect_acp();
                                                this.selected_agent_idx = i;
                                                cx.notify();
                                            }),
                                        ))
                                    })
                                    .when(!agent.builtin, |el| {
                                        el.child(
                                            div()
                                                .id(SharedString::from(format!("del-ag-{}", i)))
                                                .h(px(18.0))
                                                .px(px(6.0))
                                                .rounded(px(3.0))
                                                .cursor_pointer()
                                                .bg(theme.bg_elevated)
                                                .border_1()
                                                .border_color(theme.border)
                                                .hover(|s| {
                                                    s.bg(theme.danger).text_color(rgb(0xffffff))
                                                })
                                                .flex()
                                                .items_center()
                                                .text_size(px(11.5))
                                                .text_color(theme.danger)
                                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                    this.remove_agent(i, cx);
                                                }))
                                                .child("Remove"),
                                        )
                                    }),
                            ),
                    );
                }

                // Add Custom ACP Agent form
                rows = rows.child(
                    div()
                        .w_full()
                        .pt(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child("Add Custom ACP Agent"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text_muted)
                                .child("Any CLI speaking JSON-RPC 2.0 Agent Client Protocol over stdio."),
                        )
                        .child(self.settings_text_field(
                            "draft-ag-name",
                            "Name (e.g. Local Ollama ACP)",
                            &self.draft_agent_name,
                            self.active_input == ActiveInput::AgentName,
                            theme,
                            cx.listener(|this, _ev, window, cx| {
                                this.active_input = ActiveInput::AgentName;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(div().flex_1().child(self.settings_text_field(
                                    "draft-ag-cmd",
                                    "Command (e.g. npx, gemini, vibe)",
                                    &self.draft_agent_cmd,
                                    self.active_input == ActiveInput::AgentCommand,
                                    theme,
                                    cx.listener(|this, _ev, window, cx| {
                                        this.active_input = ActiveInput::AgentCommand;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    }),
                                )))
                                .child(div().flex_1().child(self.settings_text_field(
                                    "draft-ag-args",
                                    "Args (e.g. --acp)",
                                    &self.draft_agent_args,
                                    self.active_input == ActiveInput::AgentArgs,
                                    theme,
                                    cx.listener(|this, _ev, window, cx| {
                                        this.active_input = ActiveInput::AgentArgs;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    }),
                                ))),
                        )
                        .child(
                            div()
                                .pt(px(2.0))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("btn-add-acp-agent")
                                        .h(px(22.0))
                                        .px(px(10.0))
                                        .rounded(px(3.0))
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xffffff))
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.add_custom_agent(cx);
                                        }))
                                        .child("Add Agent"),
                                )
                                .child(self.zed_button(
                                    "btn-open-chat-from-settings",
                                    "Open AI Chat",
                                    theme,
                                    cx.listener(|this, _ev, window, cx| {
                                        this.ai_enabled = true;
                                        this.show_settings = false;
                                        this.show_ai_panel = true;
                                        this.active_input = ActiveInput::Chat;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    }),
                                )),
                        ),
                );
            }
            SettingsCategory::Controls => {
                let bindings = [
                    ("Left Click", "Zoom into clicked folder (click center to go up)"),
                    ("Left / Middle Drag", "Pan around the graph in all directions"),
                    ("Mouse Wheel", "Zoom smoothly in or out under the cursor (40%–600%)"),
                    ("Middle Click", "Reset pan and zoom back to 100%"),
                    ("Right Click", "Open folder context menu (Explorer, Copy Path, Trash)"),
                ];
                for (key, desc) in bindings {
                    rows = rows.child(
                        div()
                            .w_full()
                            .py(px(8.0))
                            .border_b_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(theme.text_secondary)
                                    .child(desc),
                            )
                            .child(
                                div()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(3.0))
                                    .bg(theme.bg_panel)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_size(px(12.0))
                                    .text_color(theme.text_primary)
                                    .child(key),
                            ),
                    );
                }
            }
        }

        // Dimmed backdrop + centered floating Zed Settings window
        div()
            .id("settings-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.show_settings = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("settings-window")
                    .w(px(780.0))
                    .h(px(520.0))
                    .rounded(px(6.0))
                    .bg(theme.bg_editor)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_xl()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            cx.stop_propagation();
                            if this.open_dropdown.is_some() {
                                this.open_dropdown = None;
                                cx.notify();
                            }
                        }),
                    )
                    // 28px Zed modal titlebar
                    .child(
                        div()
                            .w_full()
                            .h(px(28.0))
                            .px(px(10.0))
                            .bg(theme.bg_titlebar)
                            .border_b_1()
                            .border_color(theme.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(icon(IconKind::Settings, 15.0, theme.text_secondary))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .child("Settings"),
                                    ),
                            )
                            .child(self.zed_icon_only_btn(
                                "settings-close-btn",
                                IconKind::Close,
                                theme.text_secondary,
                                theme,
                                cx.listener(|this, _ev, _window, cx| {
                                    this.show_settings = false;
                                    cx.notify();
                                }),
                            )),
                    )
                    // 2-column Zed Settings body
                    .child(
                        div()
                            .flex_1()
                            .w_full()
                            .min_h_0()
                            .flex()
                            .flex_row()
                            .overflow_hidden()
                            // Left rail
                            .child(
                                div()
                                    .w(px(174.0))
                                    .h_full()
                                    .bg(theme.bg_panel)
                                    .border_r_1()
                                    .border_color(theme.border_subtle)
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(nav_items)
                                    .child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(8.0))
                                            .text_size(px(11.5))
                                            .text_color(theme.text_muted)
                                            .child("Click outside to close"),
                                    ),
                            )
                            // Right content pane
                            .child(
                                div()
                                    .id("settings-content-scroll")
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_y_scroll()
                                    .overflow_x_hidden()
                                    .px(px(18.0))
                                    .py(px(14.0))
                                    .bg(theme.bg_editor)
                                    .flex()
                                    .flex_col()
                                    // Section heading + Reset Defaults
                                    .child(
                                        div()
                                            .w_full()
                                            .pb(px(10.0))
                                            .border_b_1()
                                            .border_color(theme.border_subtle)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(15.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.text_primary)
                                                            .child(cat.label()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.5))
                                                            .text_color(theme.text_muted)
                                                            .child(cat.subtitle()),
                                                    ),
                                            )
                                            .child(self.zed_button(
                                                "settings-reset-defaults",
                                                "Reset Defaults",
                                                theme,
                                                cx.listener(|this, _ev, _window, cx| {
                                                    this.sunburst_cfg = SunburstConfig::default();
                                                    this.theme_mode = ThemeMode::Dark;
                                                    this.color_style = ColorStyle::Rainbow;
                                                    this.ui_font = "IBM Plex Sans".to_string();
                                                    this.scanner_cfg = ScannerConfig::default();
                                                    this.persist_scanner_config();
                                                    this.status_notice =
                                                        Some("Settings reset to defaults".to_string());
                                                    cx.notify();
                                                }),
                                            )),
                                    )
                                    .child(rows),
                            ),
                    ),
            )
    }

    fn settings_row(
        &self,
        title: &'static str,
        description: &'static str,
        theme: &ZedTheme,
        control: impl IntoElement,
    ) -> impl IntoElement {
        div()
            .w_full()
            .min_w_0()
            .py(px(10.0))
            .border_b_1()
            .border_color(theme.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.text_muted)
                            .child(description),
                    ),
            )
            .child(div().flex_shrink_0().child(control))
    }

    /// Authentic Zed Settings pill switch (exact match to screenshot's blue/charcoal toggle).
    fn zed_switch(
        &self,
        id: &'static str,
        checked: bool,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(30.0))
            .h(px(16.0))
            .rounded_full()
            .px(px(2.0))
            .cursor_pointer()
            .border_1()
            .border_color(if checked { theme.accent } else { theme.border })
            .bg(if checked {
                theme.accent
            } else {
                theme.bg_panel
            })
            .flex()
            .items_center()
            .when(checked, |d| d.justify_end())
            .when(!checked, |d| d.justify_start())
            .on_click(on_click)
            .child(
                div()
                    .w(px(10.0))
                    .h(px(10.0))
                    .rounded_full()
                    .bg(if checked {
                        rgb(0xffffff)
                    } else {
                        theme.text_secondary
                    }),
            )
    }

    /// Reusable Zed-style Select Dropdown with floating deferred popover menu.
    fn zed_select_dropdown(
        &self,
        id: &'static str,
        kind: DropdownKind,
        value: &str,
        options: Vec<AnyElement>,
        theme: &ZedTheme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_open = self.open_dropdown == Some(kind);
        div()
            .relative()
            .child(
                div()
                    .id(id)
                    .h(px(24.0))
                    .min_w(px(126.0))
                    .px(px(8.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(if is_open { theme.accent } else { theme.border })
                    .hover(|s| s.bg(theme.bg_hover))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.open_dropdown = if this.open_dropdown == Some(kind) {
                            None
                        } else {
                            Some(kind)
                        };
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.text_primary)
                            .child(value.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_muted)
                            .child("⇅"),
                    ),
            )
            .when(is_open, |el| {
                let mut menu = div()
                    .id(SharedString::from(format!("{}-scroll", id)))
                    .min_w(px(176.0))
                    .max_h(px(260.0))
                    .overflow_y_scroll()
                    .p(px(3.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                for opt in options {
                    menu = menu.child(opt);
                }
                el.child(deferred(
                    div()
                        .absolute()
                        .top(px(27.0))
                        .right_0()
                        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                        .child(menu),
                ))
            })
    }

    fn dropdown_option(
        &self,
        id: SharedString,
        label: &str,
        selected: bool,
        theme: &ZedTheme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(3.0))
            .cursor_pointer()
            .bg(if selected {
                theme.bg_selected
            } else {
                rgba(0x00000000)
            })
            .hover(|s| s.bg(theme.bg_hover))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .on_click(on_click)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_primary)
                    .child(label.to_string()),
            )
            .when(selected, |row| {
                row.child(icon(IconKind::Check, 13.0, theme.accent))
            })
            .into_any_element()
    }

    fn settings_text_field(
        &self,
        id: &'static str,
        placeholder: &'static str,
        value: &str,
        focused: bool,
        theme: &ZedTheme,
        on_mouse_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w_full()
            .h(px(24.0))
            .px(px(7.0))
            .rounded(px(3.0))
            .cursor_text()
            .bg(theme.bg_panel)
            .border_1()
            .border_color(if focused { theme.accent } else { theme.border })
            .flex()
            .items_center()
            .overflow_x_hidden()
            .on_mouse_down(MouseButton::Left, on_mouse_down)
            .child(if value.is_empty() {
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child(if focused {
                        format!("{} ▏", placeholder)
                    } else {
                        placeholder.to_string()
                    })
            } else {
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_primary)
                    .child(if focused {
                        format!("{}▏", value)
                    } else {
                        value.to_string()
                    })
            })
    }

    fn zed_stepper(
        &self,
        dec_id: &'static str,
        inc_id: &'static str,
        value: String,
        theme: &ZedTheme,
        on_dec: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_inc: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(
                div()
                    .id(dec_id)
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .hover(|s| s.bg(theme.bg_hover))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(on_dec)
                    .child(icon(IconKind::Minus, 14.0, theme.text_primary)),
            )
            .child(
                div()
                    .w(px(28.0))
                    .text_center()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_primary)
                    .child(value),
            )
            .child(
                div()
                    .id(inc_id)
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.border)
                    .hover(|s| s.bg(theme.bg_hover))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(on_inc)
                    .child(icon(IconKind::Plus, 14.0, theme.text_primary)),
            )
    }
}

impl Render for DiskkApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme();

        let main_area = if let Some(scan) = &self.active_scan {
            self.render_scanning_view(scan, &theme, cx).into_any_element()
        } else if let Some(tree) = self.tree.clone() {
            if self.chart_mode == ChartMode::List {
                self.render_list_view(&tree, &theme, cx).into_any_element()
            } else {
                self.render_chart_canvas(tree, theme, cx).into_any_element()
            }
        } else {
            self.render_welcome(&theme, cx).into_any_element()
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(self.ui_font.clone())
            .bg(theme.bg_editor)
            .text_color(theme.text_primary)
            .track_focus(&self.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    if this.open_dropdown.is_some() {
                        this.open_dropdown = None;
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(Self::handle_key_down))
            .child(self.render_top_strip(window, &theme, cx))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .when(self.show_left_panel, |d| {
                        d.child(self.render_left_panel(&theme, cx))
                    })
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(self.render_center_tab_bar(&theme, cx))
                            .child(self.render_breadcrumb_row(&theme, cx))
                            .child(div().flex_1().w_full().min_h_0().child(main_area)),
                    )
                    .when(self.show_right_panel, |d| {
                        d.child(self.render_right_panel(&theme, cx))
                    })
                    .when(self.ai_enabled && self.show_ai_panel, |d| {
                        d.child(self.render_ai_sidebar(&theme, cx))
                    }),
            )
            .child(self.render_status_bar(&theme, cx))
            .when(self.show_settings, |d| {
                d.child(self.render_settings_modal(&theme, cx))
            })
    }
}

//! Indentation-based `.momo` screenplay and chat-sim language.
//!
//! Reads like a screenplay and compiles to:
//! - [`momo_scene::Scene`] (for the visual canvas & undo/redo)
//! - Momoscript YAML (`paras/<lang>/*.yaml`)
//! - [`BlueprintNode`]s (1-to-1 mapping for the Story / Blueprint graph)
//!
//! Module blocks such as `chat` register through [`BlockRegistry`], mirroring
//! how UI elements register in `ElementRegistry`.

#![warn(missing_docs)]
#![deny(unsafe_code)]

use anyhow::Result;
use momo_scene::{
    Appearance, CornerRadius, Fill, Interaction, Layout, Scene, SceneNode, Stroke, Transform,
    Typography,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Diagnostic severity for Monaco editor markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Fatal syntax or semantic error.
    Error,
    /// Non-fatal lint (e.g. unreachable target).
    Warning,
}

/// Source diagnostic with 1-based line and column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub col: usize,
    /// Error or warning.
    pub severity: Severity,
    /// Human-readable message.
    pub message: String,
}

/// Parsed `.momo` file containing top-level blocks and any diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MomoFile {
    /// Top-level `scene`, `label`, and module blocks (e.g. `chat`).
    pub blocks: Vec<Block>,
    /// Compile-time syntax and `goto` validation diagnostics.
    pub diagnostics: Vec<Diagnostic>,
}

/// A top-level block in a `.momo` file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Block {
    /// `scene <id>`
    Scene {
        /// Scene identifier.
        id: String,
        /// Optional `theme: <name>` property.
        theme: Option<String>,
        /// Statements inside the scene.
        stmts: Vec<Stmt>,
    },
    /// `label <id>:`
    Label {
        /// Label identifier.
        id: String,
        /// Statements inside the label.
        stmts: Vec<Stmt>,
    },
    /// Module-contributed block (e.g. `chat <id>`).
    Module {
        /// Block keyword (`chat`, etc.).
        module_kind: String,
        /// Block identifier.
        id: String,
        /// Key-value headers (e.g. `with: mina`).
        headers: HashMap<String, String>,
        /// Statements inside the block.
        stmts: Vec<Stmt>,
    },
}

/// One statement inside a `.momo` block, mapping 1-to-1 to a [`BlueprintNode`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Stmt {
    /// `who: "text"` or `"text"` with optional `after <time>`.
    Dialogue {
        /// 1-based source line.
        line: usize,
        /// Speaker name, or `None` for narration.
        speaker: Option<String>,
        /// Dialogue text (may contain `{inline}` tags).
        text: String,
        /// Optional typing/display delay in milliseconds.
        after_ms: Option<u64>,
    },
    /// `bg <asset> [with <transition> <time>]`
    Background {
        /// 1-based source line.
        line: usize,
        /// Asset identifier or path.
        asset: String,
        /// Optional transition name (`fade`, `dissolve`, etc.).
        transition: Option<String>,
        /// Optional transition duration in milliseconds.
        duration_ms: Option<u64>,
    },
    /// `show <char> [pose] [at <pos>]`
    Show {
        /// 1-based source line.
        line: usize,
        /// Character ID.
        character: String,
        /// Optional pose/expression.
        pose: Option<String>,
        /// Optional position (`left`, `center`, `right`, or `0.0..1.0`).
        at: Option<String>,
    },
    /// `hide <char>`
    Hide {
        /// 1-based source line.
        line: usize,
        /// Character ID.
        character: String,
    },
    /// `play <channel> <asset>`
    Play {
        /// 1-based source line.
        line: usize,
        /// Audio channel (`bgm`, `sfx`, `voice`).
        channel: String,
        /// Asset identifier.
        asset: String,
    },
    /// `ask:` or `reply:` choice block.
    Ask {
        /// 1-based source line.
        line: usize,
        /// `true` when authored as `reply:` inside a `chat` block.
        is_reply: bool,
        /// Choice branches.
        choices: Vec<ChoiceBranch>,
    },
    /// `if <cond>:` ... `else:` ...
    If {
        /// 1-based source line.
        line: usize,
        /// Condition expression.
        cond: String,
        /// Statements when true.
        then_stmts: Vec<Stmt>,
        /// Statements when false.
        else_stmts: Vec<Stmt>,
    },
    /// `var = expr`, `var += expr`, `var -= expr`
    Assign {
        /// 1-based source line.
        line: usize,
        /// Variable path (`affection`, `mina.mood`).
        target: String,
        /// Operator (`=`, `+=`, `-=`).
        op: String,
        /// Right-hand expression.
        expr: String,
    },
    /// `goto <label>`
    Goto {
        /// 1-based source line.
        line: usize,
        /// Target scene or label ID.
        target: String,
    },
    /// `open <module> <id> [as <mode>]`
    Open {
        /// 1-based source line.
        line: usize,
        /// Module name (`chat`, etc.).
        module_name: String,
        /// Target block/thread ID.
        target: String,
        /// Presentation mode (`overlay`, `full`, etc.).
        mode: Option<String>,
    },
    /// `send <kind> <asset>` (chat module).
    Send {
        /// 1-based source line.
        line: usize,
        /// Media kind (`image`, `video`, etc.).
        media_kind: String,
        /// Asset name.
        asset: String,
    },
    /// `skip "<label>"` (chat module).
    Skip {
        /// 1-based source line.
        line: usize,
        /// Skip label.
        label: String,
    },
}

/// One branch inside an `ask:` or `reply:` block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceBranch {
    /// Choice text shown to the player.
    pub label: String,
    /// Statements executed when chosen.
    pub stmts: Vec<Stmt>,
}

/// One node in the Blueprint / Story graph derived 1-to-1 from a [`Stmt`] or [`Block`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlueprintNode {
    /// Unique node ID.
    pub id: String,
    /// Node category (`Event: On Scene Start`, `Say Dialogue`, `Choice`, `Branch`, etc.).
    pub kind: String,
    /// Short summary label.
    pub label: String,
    /// Outgoing target IDs (`goto`, `open`, or sequential).
    pub next: Vec<String>,
}

/// Registry of module-contributed top-level block keywords (e.g. `chat`).
#[derive(Debug, Clone, Default)]
pub struct BlockRegistry {
    module_blocks: HashSet<String>,
}

impl BlockRegistry {
    /// Create a registry with default core awareness; call [`Self::register`] for module blocks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a registry with Momo's standard `chat` module block pre-registered.
    #[must_use]
    pub fn with_standard_modules() -> Self {
        let mut r = Self::new();
        r.register("chat");
        r
    }

    /// Register a module-contributed block keyword (e.g. `"chat"`).
    pub fn register(&mut self, keyword: impl Into<String>) {
        self.module_blocks.insert(keyword.into());
    }

    /// Returns `true` if `keyword` is a registered module block.
    #[must_use]
    pub fn has(&self, keyword: &str) -> bool {
        self.module_blocks.contains(keyword)
    }
}

/// Complete parse + compilation result for a `.momo` source string.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MomoCompileResult {
    /// Parsed AST.
    pub file: MomoFile,
    /// First `scene` block compiled to [`Scene`], if any.
    pub scene: Option<Scene>,
    /// Compiled Momoscript YAML (`paras/<lang>/*.yaml`).
    pub yaml: String,
    /// 1-to-1 Blueprint graph nodes.
    pub blueprint: Vec<BlueprintNode>,
}

#[derive(Debug, Clone)]
struct SrcLine {
    no: usize,
    indent: usize,
    text: String,
}

fn preprocess_lines(source: &str) -> Vec<SrcLine> {
    let mut out = Vec::new();
    let mut in_block_comment = false;

    for (idx, raw) in source.lines().enumerate() {
        let line_no = idx + 1;
        let mut s = raw.to_string();

        if in_block_comment {
            if let Some(end) = s.find("-#") {
                s = s[end + 2..].to_string();
                in_block_comment = false;
            } else {
                continue;
            }
        }
        while let Some(start) = s.find("#-") {
            if let Some(end_rel) = s[start + 2..].find("-#") {
                let end = start + 2 + end_rel + 2;
                s = format!("{}{}", &s[..start], &s[end..]);
            } else {
                s = s[..start].to_string();
                in_block_comment = true;
                break;
            }
        }

        // Strip `#` line comments outside double quotes.
        let stripped = strip_line_comment(&s);
        let trimmed_end = stripped.trim_end();
        if trimmed_end.trim().is_empty() {
            continue;
        }
        let indent = trimmed_end.chars().take_while(|c| *c == ' ').count();
        out.push(SrcLine {
            no: line_no,
            indent,
            text: trimmed_end.trim().to_string(),
        });
    }
    out
}

fn strip_line_comment(s: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &s[..i],
            _ => {}
        }
    }
    s
}

/// Parse a `.momo` source string using the given [`BlockRegistry`].
#[must_use]
pub fn parse_momo(source: &str, registry: &BlockRegistry) -> MomoFile {
    let lines = preprocess_lines(source);
    let mut blocks = Vec::new();
    let mut diagnostics = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = &lines[i];
        if let Some(rest) = line.text.strip_prefix("scene ") {
            let id = rest.trim().trim_end_matches(':').to_string();
            i += 1;
            let (theme, headers, stmts, next_i) =
                parse_block_body(&lines, i, line.indent, &mut diagnostics);
            let _ = headers;
            blocks.push(Block::Scene { id, theme, stmts });
            i = next_i;
        } else if let Some(rest) = line.text.strip_prefix("label ") {
            let id = rest.trim().trim_end_matches(':').to_string();
            i += 1;
            let (_theme, _headers, stmts, next_i) =
                parse_block_body(&lines, i, line.indent, &mut diagnostics);
            blocks.push(Block::Label { id, stmts });
            i = next_i;
        } else if let Some((kw, rest)) = line.text.split_once(' ') {
            if registry.has(kw) {
                let id = rest.trim().trim_end_matches(':').to_string();
                i += 1;
                let (_theme, headers, stmts, next_i) =
                    parse_block_body(&lines, i, line.indent, &mut diagnostics);
                blocks.push(Block::Module {
                    module_kind: kw.to_string(),
                    id,
                    headers,
                    stmts,
                });
                i = next_i;
                continue;
            }
            diagnostics.push(Diagnostic {
                line: line.no,
                col: 1,
                severity: Severity::Error,
                message: format!("unknown top-level block {:?}", line.text),
            });
            i += 1;
        } else {
            diagnostics.push(Diagnostic {
                line: line.no,
                col: 1,
                severity: Severity::Error,
                message: format!("expected scene, label, or module block, found {:?}", line.text),
            });
            i += 1;
        }
    }

    validate_gotos(&blocks, &mut diagnostics);
    MomoFile {
        blocks,
        diagnostics,
    }
}

fn parse_block_body(
    lines: &[SrcLine],
    mut i: usize,
    parent_indent: usize,
    diags: &mut Vec<Diagnostic>,
) -> (Option<String>, HashMap<String, String>, Vec<Stmt>, usize) {
    let mut theme = None;
    let mut headers = HashMap::new();
    let mut stmts = Vec::new();

    if i >= lines.len() || lines[i].indent <= parent_indent {
        return (theme, headers, stmts, i);
    }
    let body_indent = lines[i].indent;

    while i < lines.len() && lines[i].indent >= body_indent {
        let cur = &lines[i];
        if let Some(val) = cur.text.strip_prefix("theme:") {
            theme = Some(val.trim().to_string());
            i += 1;
        } else if let Some(val) = cur.text.strip_prefix("with:") {
            headers.insert("with".to_string(), val.trim().to_string());
            i += 1;
        } else {
            let (stmt, next_i) = parse_stmt(lines, i, diags);
            if let Some(s) = stmt {
                stmts.push(s);
            }
            i = next_i;
        }
    }

    (theme, headers, stmts, i)
}

fn parse_stmt(lines: &[SrcLine], i: usize, diags: &mut Vec<Diagnostic>) -> (Option<Stmt>, usize) {
    let cur = &lines[i];
    let text = cur.text.as_str();

    if text == "ask:" || text == "reply:" {
        let is_reply = text == "reply:";
        let (choices, next_i) = parse_choices(lines, i + 1, cur.indent, diags);
        return (
            Some(Stmt::Ask {
                line: cur.no,
                is_reply,
                choices,
            }),
            next_i,
        );
    }

    if let Some(rest) = text.strip_prefix("if ") {
        let cond = rest.trim_end_matches(':').trim().to_string();
        let mut next_i = i + 1;
        let then_stmts = if next_i < lines.len() && lines[next_i].indent > cur.indent {
            let (_, _, s, ni) = parse_block_body(lines, next_i, cur.indent, diags);
            next_i = ni;
            s
        } else {
            Vec::new()
        };
        let mut else_stmts = Vec::new();
        if next_i < lines.len() && lines[next_i].indent == cur.indent && lines[next_i].text == "else:" {
            next_i += 1;
            if next_i < lines.len() && lines[next_i].indent > cur.indent {
                let (_, _, s, ni) = parse_block_body(lines, next_i, cur.indent, diags);
                next_i = ni;
                else_stmts = s;
            }
        }
        return (
            Some(Stmt::If {
                line: cur.no,
                cond,
                then_stmts,
                else_stmts,
            }),
            next_i,
        );
    }

    (parse_single_line_stmt(cur.no, text, diags), i + 1)
}

fn parse_choices(
    lines: &[SrcLine],
    mut i: usize,
    ask_indent: usize,
    diags: &mut Vec<Diagnostic>,
) -> (Vec<ChoiceBranch>, usize) {
    let mut choices = Vec::new();
    if i >= lines.len() || lines[i].indent <= ask_indent {
        return (choices, i);
    }
    let item_indent = lines[i].indent;

    while i < lines.len() && lines[i].indent == item_indent {
        let cur = &lines[i];
        if let Some((q, rhs)) = split_quoted_arrow(&cur.text) {
            let mut stmts = Vec::new();
            let rhs_trim = rhs.trim();
            if !rhs_trim.is_empty() {
                if let Some(s) = parse_single_line_stmt(cur.no, rhs_trim, diags) {
                    stmts.push(s);
                }
                i += 1;
            } else {
                i += 1;
                if i < lines.len() && lines[i].indent > item_indent {
                    let (_, _, body, ni) = parse_block_body(lines, i, item_indent, diags);
                    stmts = body;
                    i = ni;
                }
            }
            choices.push(ChoiceBranch { label: q, stmts });
        } else {
            diags.push(Diagnostic {
                line: cur.no,
                col: 1,
                severity: Severity::Error,
                message: format!("expected '\"choice\" -> ...', found {:?}", cur.text),
            });
            i += 1;
        }
    }
    (choices, i)
}

fn split_quoted_arrow(s: &str) -> Option<(String, &str)> {
    let rest = s.strip_prefix('"')?;
    let end = find_closing_quote(rest)?;
    let label = rest[..end].to_string();
    let after = rest[end + 1..].trim_start();
    let rhs = after.strip_prefix("->")?;
    Some((label, rhs))
}

fn find_closing_quote(s: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
        } else if c == '"' {
            return Some(i);
        }
    }
    None
}

fn parse_single_line_stmt(line_no: usize, text: &str, diags: &mut Vec<Diagnostic>) -> Option<Stmt> {
    // Narration: "..." [after <time>]
    if let Some(rest) = text.strip_prefix('"') {
        if let Some(end) = find_closing_quote(rest) {
            let line_text = rest[..end].to_string();
            let tail = rest[end + 1..].trim();
            return Some(Stmt::Dialogue {
                line: line_no,
                speaker: None,
                text: line_text,
                after_ms: parse_after_modifier(tail),
            });
        }
    }

    // Speaker dialogue: who: "..." [after <time>]
    if let Some((who, after_colon)) = text.split_once(':') {
        let who_trim = who.trim();
        let rhs = after_colon.trim();
        if !who_trim.contains(' ') && rhs.starts_with('"') {
            if let Some(rest) = rhs.strip_prefix('"') {
                if let Some(end) = find_closing_quote(rest) {
                    let line_text = rest[..end].to_string();
                    let tail = rest[end + 1..].trim();
                    return Some(Stmt::Dialogue {
                        line: line_no,
                        speaker: Some(who_trim.to_string()),
                        text: line_text,
                        after_ms: parse_after_modifier(tail),
                    });
                }
            }
        }
    }

    if let Some(rest) = text.strip_prefix("bg ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if let Some(asset) = parts.first() {
            let mut transition = None;
            let mut duration_ms = None;
            if parts.get(1).copied() == Some("with") {
                transition = parts.get(2).map(|s| (*s).to_string());
                duration_ms = parts.get(3).and_then(|s| parse_duration_ms(s));
            }
            return Some(Stmt::Background {
                line: line_no,
                asset: (*asset).to_string(),
                transition,
                duration_ms,
            });
        }
    }

    if let Some(rest) = text.strip_prefix("show ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if let Some(character) = parts.first() {
            let mut pose = None;
            let mut at = None;
            let mut idx = 1;
            if idx < parts.len() && parts[idx] != "at" {
                pose = Some(parts[idx].to_string());
                idx += 1;
            }
            if idx + 1 < parts.len() && parts[idx] == "at" {
                at = Some(parts[idx + 1].to_string());
            }
            return Some(Stmt::Show {
                line: line_no,
                character: (*character).to_string(),
                pose,
                at,
            });
        }
    }

    if let Some(rest) = text.strip_prefix("hide ") {
        return Some(Stmt::Hide {
            line: line_no,
            character: rest.trim().to_string(),
        });
    }

    if let Some(rest) = text.strip_prefix("play ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 2 {
            return Some(Stmt::Play {
                line: line_no,
                channel: parts[0].to_string(),
                asset: parts[1].to_string(),
            });
        }
    }

    if let Some(rest) = text.strip_prefix("goto ") {
        return Some(Stmt::Goto {
            line: line_no,
            target: rest.trim().to_string(),
        });
    }

    if let Some(rest) = text.strip_prefix("open ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 2 {
            let mode = if parts.get(2).copied() == Some("as") {
                parts.get(3).map(|s| (*s).to_string())
            } else {
                None
            };
            return Some(Stmt::Open {
                line: line_no,
                module_name: parts[0].to_string(),
                target: parts[1].to_string(),
                mode,
            });
        }
    }

    if let Some(rest) = text.strip_prefix("send ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 2 {
            return Some(Stmt::Send {
                line: line_no,
                media_kind: parts[0].to_string(),
                asset: parts[1].to_string(),
            });
        }
    }

    if let Some(rest) = text.strip_prefix("skip ") {
        return Some(Stmt::Skip {
            line: line_no,
            label: rest.trim().trim_matches('"').to_string(),
        });
    }

    for op in ["+=", "-=", "="] {
        if let Some((lhs, rhs)) = text.split_once(op) {
            return Some(Stmt::Assign {
                line: line_no,
                target: lhs.trim().to_string(),
                op: op.to_string(),
                expr: rhs.trim().to_string(),
            });
        }
    }

    diags.push(Diagnostic {
        line: line_no,
        col: 1,
        severity: Severity::Error,
        message: format!("unrecognized statement {text:?}"),
    });
    None
}

fn parse_after_modifier(tail: &str) -> Option<u64> {
    tail.strip_prefix("after ")
        .and_then(|s| parse_duration_ms(s.trim()))
}

fn parse_duration_ms(s: &str) -> Option<u64> {
    if let Some(ms) = s.strip_suffix("ms") {
        ms.trim().parse::<u64>().ok()
    } else if let Some(sec) = s.strip_suffix('s') {
        sec.trim().parse::<f64>().ok().map(|v| (v * 1000.0).round() as u64)
    } else {
        None
    }
}

fn validate_gotos(blocks: &[Block], diags: &mut Vec<Diagnostic>) {
    let mut defined = HashSet::new();
    for b in blocks {
        match b {
            Block::Scene { id, .. } | Block::Label { id, .. } | Block::Module { id, .. } => {
                defined.insert(id.as_str());
            }
        }
    }
    for b in blocks {
        let stmts = match b {
            Block::Scene { stmts, .. }
            | Block::Label { stmts, .. }
            | Block::Module { stmts, .. } => stmts,
        };
        check_stmt_gotos(stmts, &defined, diags);
    }
}

fn check_stmt_gotos(stmts: &[Stmt], defined: &HashSet<&str>, diags: &mut Vec<Diagnostic>) {
    for s in stmts {
        match s {
            Stmt::Goto { line, target } => {
                if !defined.contains(target.as_str()) {
                    diags.push(Diagnostic {
                        line: *line,
                        col: 1,
                        severity: Severity::Warning,
                        message: format!("goto target {target:?} is not defined in this file"),
                    });
                }
            }
            Stmt::Ask { choices, .. } => {
                for c in choices {
                    check_stmt_gotos(&c.stmts, defined, diags);
                }
            }
            Stmt::If {
                then_stmts,
                else_stmts,
                ..
            } => {
                check_stmt_gotos(then_stmts, defined, diags);
                check_stmt_gotos(else_stmts, defined, diags);
            }
            _ => {}
        }
    }
}

/// Parse and compile `.momo` source into [`MomoCompileResult`].
///
/// # Errors
/// Returns an error only if YAML serialization fails; syntax and semantic issues
/// are reported in [`MomoFile::diagnostics`].
pub fn compile_momo(
    source: &str,
    registry: &BlockRegistry,
    width: f32,
    height: f32,
) -> Result<MomoCompileResult> {
    let file = parse_momo(source, registry);
    let scene = to_scene(&file, width, height);
    let yaml = to_momoscript_yaml(&file)?;
    let blueprint = to_blueprint(&file);
    Ok(MomoCompileResult {
        file,
        scene,
        yaml,
        blueprint,
    })
}

/// Compile the first `scene` block of a [`MomoFile`] into a [`Scene`] AST.
#[must_use]
pub fn to_scene(file: &MomoFile, width: f32, height: f32) -> Option<Scene> {
    let Block::Scene { id, theme: _, stmts } = file
        .blocks
        .iter()
        .find(|b| matches!(b, Block::Scene { .. }))?
    else {
        return None;
    };

    let mut scene = Scene::new(id, id, width, height);
    for (idx, stmt) in stmts.iter().enumerate() {
        match stmt {
            Stmt::Background { asset, .. } => {
                scene.background = Some(asset.clone());
            }
            Stmt::Show {
                character,
                pose,
                at,
                ..
            } => {
                let x = match at.as_deref() {
                    Some("left") => 180.0,
                    Some("right") => width - 660.0,
                    _ => (width - 480.0) / 2.0,
                };
                scene.nodes.push(SceneNode {
                    id: format!("sprite_{character}_{idx}"),
                    name: format!("{character} ({})", pose.as_deref().unwrap_or("neutral")),
                    kind: "sprite".to_string(),
                    component_ref: None,
                    visible: true,
                    locked: false,
                    transform: Transform {
                        x,
                        y: height - 900.0,
                        width: 480.0,
                        height: 900.0,
                        ..Default::default()
                    },
                    appearance: Appearance::default(),
                    layout: None,
                    typography: None,
                    interaction: None,
                    props: HashMap::from([
                        ("character".to_string(), serde_json::json!(character)),
                        (
                            "pose".to_string(),
                            serde_json::json!(pose.as_deref().unwrap_or("neutral")),
                        ),
                    ]),
                    children: Vec::new(),
                });
            }
            Stmt::Dialogue { speaker, text, .. } => {
                scene.nodes.push(SceneNode {
                    id: format!("dialogue_{idx}"),
                    name: "Dialogue Box".to_string(),
                    kind: "dialogue-box".to_string(),
                    component_ref: None,
                    visible: true,
                    locked: false,
                    transform: Transform {
                        x: 120.0,
                        y: height - 340.0,
                        width: width - 240.0,
                        height: 280.0,
                        ..Default::default()
                    },
                    appearance: Appearance {
                        fills: vec![Fill::Solid {
                            color: "rgba(43, 27, 61, 0.9)".to_string(),
                        }],
                        strokes: vec![Stroke {
                            color: "$theme.accent".to_string(),
                            width: 3.0,
                        }],
                        corner_radius: CornerRadius::Uniform(24.0),
                        ..Default::default()
                    },
                    layout: None,
                    typography: Some(Typography::default()),
                    interaction: Some(Interaction {
                        on_click: Some("advance".to_string()),
                        visible_when: None,
                    }),
                    props: HashMap::from([
                        (
                            "speaker".to_string(),
                            serde_json::json!(speaker.as_deref().unwrap_or("")),
                        ),
                        ("text".to_string(), serde_json::json!(text)),
                    ]),
                    children: Vec::new(),
                });
            }
            Stmt::Ask { choices, .. } => {
                scene.nodes.push(SceneNode {
                    id: format!("choices_{idx}"),
                    name: "Choice List".to_string(),
                    kind: "choice-list".to_string(),
                    component_ref: None,
                    visible: true,
                    locked: false,
                    transform: Transform {
                        x: (width - 720.0) / 2.0,
                        y: 320.0,
                        width: 720.0,
                        height: (choices.len() as f32 * 96.0).max(160.0),
                        ..Default::default()
                    },
                    appearance: Appearance {
                        fills: vec![Fill::Solid {
                            color: "rgba(43, 27, 61, 0.85)".to_string(),
                        }],
                        corner_radius: CornerRadius::Uniform(20.0),
                        ..Default::default()
                    },
                    layout: Some(Layout {
                        direction: "column".to_string(),
                        gap: 14.0,
                        padding: 20.0,
                        align: "center".to_string(),
                    }),
                    typography: Some(Typography::default()),
                    interaction: None,
                    props: HashMap::from([(
                        "prompt".to_string(),
                        serde_json::json!(
                            choices
                                .iter()
                                .map(|c| c.label.as_str())
                                .collect::<Vec<_>>()
                                .join(" / ")
                        ),
                    )]),
                    children: Vec::new(),
                });
            }
            _ => {}
        }
    }
    Some(scene)
}

#[derive(Serialize)]
struct YamlPara {
    tag: String,
    texts: Vec<serde_yaml::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
}

/// Compile a [`MomoFile`] into Momoscript YAML paragraphs.
///
/// # Errors
/// Returns an error if YAML serialization fails.
pub fn to_momoscript_yaml(file: &MomoFile) -> Result<String> {
    let mut paras = Vec::new();
    for block in &file.blocks {
        let (tag, stmts) = match block {
            Block::Scene { id, stmts, .. }
            | Block::Label { id, stmts }
            | Block::Module { id, stmts, .. } => (id.clone(), stmts),
        };
        let mut texts = Vec::new();
        let mut next = None;
        emit_yaml_stmts(stmts, &mut texts, &mut next);
        paras.push(YamlPara { tag, texts, next });
    }
    Ok(serde_yaml::to_string(&paras)?)
}

fn emit_yaml_stmts(
    stmts: &[Stmt],
    texts: &mut Vec<serde_yaml::Value>,
    next: &mut Option<String>,
) {
    for stmt in stmts {
        match stmt {
            Stmt::Dialogue { speaker, text, .. } => {
                let line = match speaker {
                    Some(who) => format!("\\ch({who}) {text}"),
                    None => text.clone(),
                };
                texts.push(serde_yaml::Value::String(line));
            }
            Stmt::Ask { choices, .. } => {
                let labels: Vec<serde_yaml::Value> = choices
                    .iter()
                    .map(|c| serde_yaml::Value::String(c.label.clone()))
                    .collect();
                let mut map = serde_yaml::Mapping::new();
                map.insert(
                    serde_yaml::Value::String("switches".to_string()),
                    serde_yaml::Value::Sequence(labels),
                );
                texts.push(serde_yaml::Value::Mapping(map));
            }
            Stmt::If {
                then_stmts,
                else_stmts,
                ..
            } => {
                emit_yaml_stmts(then_stmts, texts, next);
                emit_yaml_stmts(else_stmts, texts, next);
            }
            Stmt::Goto { target, .. } => {
                if next.is_none() {
                    *next = Some(target.clone());
                }
            }
            Stmt::Open { target, .. } => {
                let mut inner = serde_yaml::Mapping::new();
                inner.insert(
                    serde_yaml::Value::String("event".to_string()),
                    serde_yaml::Value::String(format!("open_{target}")),
                );
                let mut outer = serde_yaml::Mapping::new();
                outer.insert(
                    serde_yaml::Value::String("wait_for".to_string()),
                    serde_yaml::Value::Mapping(inner),
                );
                texts.push(serde_yaml::Value::Mapping(outer));
            }
            _ => {}
        }
    }
}

/// Map every block and statement in `file` 1-to-1 to [`BlueprintNode`]s.
#[must_use]
pub fn to_blueprint(file: &MomoFile) -> Vec<BlueprintNode> {
    let mut nodes = Vec::new();
    for (b_idx, block) in file.blocks.iter().enumerate() {
        let (kind, id, stmts) = match block {
            Block::Scene { id, stmts, .. } => ("Event: On Scene Start", id.as_str(), stmts),
            Block::Label { id, stmts } => ("Label", id.as_str(), stmts),
            Block::Module {
                module_kind,
                id,
                stmts,
                ..
            } => (
                if module_kind == "chat" {
                    "Chat module graph"
                } else {
                    "Module graph"
                },
                id.as_str(),
                stmts,
            ),
        };
        nodes.push(BlueprintNode {
            id: format!("block_{b_idx}_{id}"),
            kind: kind.to_string(),
            label: id.to_string(),
            next: Vec::new(),
        });
        for (s_idx, stmt) in stmts.iter().enumerate() {
            let (s_kind, s_label, next) = match stmt {
                Stmt::Dialogue { speaker, text, .. } => (
                    if speaker.is_some() {
                        "Say Dialogue"
                    } else {
                        "Say (no speaker)"
                    },
                    text.clone(),
                    Vec::new(),
                ),
                Stmt::Background { asset, .. } => ("Set Background", asset.clone(), Vec::new()),
                Stmt::Show { character, .. } => ("Show Character", character.clone(), Vec::new()),
                Stmt::Hide { character, .. } => ("Hide Character", character.clone(), Vec::new()),
                Stmt::Play { channel, asset, .. } => {
                    ("Play Audio", format!("{channel} {asset}"), Vec::new())
                }
                Stmt::Ask { choices, .. } => (
                    "Choice",
                    format!("{} option(s)", choices.len()),
                    Vec::new(),
                ),
                Stmt::If { cond, .. } => ("Branch", cond.clone(), Vec::new()),
                Stmt::Assign { target, op, expr, .. } => {
                    ("Set Variable", format!("{target} {op} {expr}"), Vec::new())
                }
                Stmt::Goto { target, .. } => ("Jump", target.clone(), vec![target.clone()]),
                Stmt::Open {
                    module_name,
                    target,
                    ..
                } => (
                    "Open Chat Overlay",
                    format!("{module_name} {target}"),
                    vec![target.clone()],
                ),
                Stmt::Send {
                    media_kind, asset, ..
                } => ("Send Media", format!("{media_kind} {asset}"), Vec::new()),
                Stmt::Skip { label, .. } => ("Skip", label.clone(), Vec::new()),
            };
            nodes.push(BlueprintNode {
                id: format!("stmt_{b_idx}_{s_idx}"),
                kind: s_kind.to_string(),
                label: s_label,
                next,
            });
        }
    }
    nodes
}

/// Decompile a [`Scene`] into clean `.momo` screenplay source.
#[must_use]
pub fn scene_to_momo(scene: &Scene) -> String {
    let mut out = format!("scene {}\n", scene.id);
    if let Some(bg) = &scene.background {
        out.push_str(&format!("  bg {bg}\n"));
    }
    for node in &scene.nodes {
        match node.kind.as_str() {
            "sprite" => {
                let ch = node
                    .props
                    .get("character")
                    .and_then(|v| v.as_str())
                    .unwrap_or("character");
                let pose = node
                    .props
                    .get("pose")
                    .and_then(|v| v.as_str())
                    .unwrap_or("neutral");
                out.push_str(&format!("  show {ch} {pose}\n"));
            }
            "dialogue-box" => {
                let who = node
                    .props
                    .get("speaker")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let text = node
                    .props
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if who.is_empty() {
                    out.push_str(&format!("  \"{}\"\n", text.replace('"', "\\\"")));
                } else {
                    out.push_str(&format!("  {who}: \"{}\"\n", text.replace('"', "\\\"")));
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_screenplay_and_chat_block_and_compiles_to_scene_and_yaml() {
        let src = r#"
# scenes/start.momo
scene cafe_meeting
  theme: warm_dusk
  bg cafe_day with fade 0.4

  show mina happy at right
  mina: "You actually came!"

  ask:
    "Of course I did" ->
      affection += 1
      mina: "Good. I was nervous."
    "I was nearby" ->
      mina.mood = cool
      goto cold_start

  if affection >= 3:
    open chat mina_dm as overlay
  else:
    goto rooftop_night

chat mina_dm
  with: mina
  mina: "Are you free tonight?" after 1.2s
  reply:
    "Sure" -> goto movie_night
    "Busy, sorry" -> mina: "Maybe next time."
  send image mina_selfie
  skip "next day"

label cold_start:
  "Cold start."

label rooftop_night:
  "Rooftop."

label movie_night:
  "Movie night."
"#;

        let reg = BlockRegistry::with_standard_modules();
        let res = compile_momo(src, &reg, 1920.0, 1080.0).unwrap();

        assert!(
            res.file.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            res.file.diagnostics
        );
        let scene = res.scene.expect("scene should compile");
        assert_eq!(scene.id, "cafe_meeting");
        assert_eq!(scene.background.as_deref(), Some("cafe_day"));
        assert!(scene.nodes.iter().any(|n| n.kind == "sprite"));
        assert!(scene.nodes.iter().any(|n| n.kind == "dialogue-box"));
        assert!(scene.nodes.iter().any(|n| n.kind == "choice-list"));
        assert!(res.yaml.contains("cafe_meeting"));
        assert!(res.yaml.contains("wait_for"));
        assert!(!res.blueprint.is_empty());
    }

    #[test]
    fn warns_on_undefined_goto_target() {
        let src = "scene intro\n  goto missing_scene\n";
        let reg = BlockRegistry::with_standard_modules();
        let file = parse_momo(src, &reg);
        assert_eq!(file.diagnostics.len(), 1);
        assert_eq!(file.diagnostics[0].severity, Severity::Warning);
        assert!(file.diagnostics[0].message.contains("missing_scene"));
    }
}

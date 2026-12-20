//! Sidebar conversation discovery for ChatGPT Windows desktop app.
//!
//! Supports ChatGPT 26.1215.x+ (English & localized):
//! - Project lists: `ListControl` named `Chats in <project>` (EN) or `<project>中的已安排任务` / `<project>中的聊天` (ZH)
//! - Pinned section: `Pinned` / `已固定` -> `ListControl` -> `ListItemControl` -> `ButtonControl`
//! - Recents section: `Recents` / `最近` -> `ListControl` -> `ListItemControl` -> `ButtonControl`

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::reader::UiNode;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConversationGroup {
    pub project: String,
    pub is_project: bool,
    pub conversations: Vec<String>,
}

const ACTION_BUTTON_NAMES: &[&str] = &[
    "Pin chat",
    "Unpin chat",
    "Archive chat",
    "Delete chat",
    "Rename chat",
    "More options",
    "Pinned options",
    "Project sidebar options",
    "Chat sidebar options",
    "Add new project",
    "New chat outside a project",
    "固定聊天",
    "取消固定",
    "归档聊天",
];

fn is_action_button(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return true;
    }
    if ACTION_BUTTON_NAMES.iter().any(|&a| a.eq_ignore_ascii_case(trimmed)) {
        return true;
    }
    let lower = trimmed.to_lowercase();
    lower.starts_with("project actions for ")
        || lower.starts_with("start new chat in ")
        || lower.starts_with("new chat in ")
        || lower.starts_with("create in ")
}

fn extract_project_list_name(list_name: &str) -> Option<String> {
    let trimmed = list_name.trim();
    if let Some(rest) = trimmed.strip_prefix("Chats in ") {
        let proj = rest.trim();
        if !proj.is_empty() {
            return Some(proj.to_string());
        }
    }
    for suffix in &["中的已安排任务", "中的聊天", "中的对话"] {
        if let Some(prefix) = trimmed.strip_suffix(suffix) {
            let proj = prefix.trim();
            if !proj.is_empty() {
                return Some(proj.to_string());
            }
        }
    }
    None
}

fn clean_list_item_fallback(name: &str) -> String {
    let mut s = name.trim();
    for prefix in &["Pinned chat", "Unread", "已固定聊天", "未读"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
        }
    }
    s.to_string()
}

/// Extract the conversation title from a `ListItemControl` subtree starting at `item_idx`.
/// Returns `None` if this list item is actually a project folder container rather than a chat.
fn extract_chat_from_list_item(nodes: &[UiNode], item_idx: usize) -> Option<String> {
    let item = &nodes[item_idx];
    let item_depth = item.depth;

    let mut first_chat_btn: Option<String> = None;
    for node in nodes.iter().skip(item_idx + 1) {
        if node.depth <= item_depth {
            break;
        }
        // If this ListItem contains a nested project chat list or project action button,
        // it's a project folder row, not a standalone chat!
        if node.kind == "ListControl" && extract_project_list_name(&node.name).is_some() {
            return None;
        }
        if node.kind == "ButtonControl" {
            let lower = node.name.trim().to_lowercase();
            if lower.starts_with("project actions for ")
                || lower.starts_with("start new chat in ")
                || lower.starts_with("new chat in ")
            {
                return None;
            }
            if first_chat_btn.is_none() && !is_action_button(&node.name) {
                first_chat_btn = Some(node.name.trim().to_string());
            }
        }
    }

    if let Some(title) = first_chat_btn {
        if !title.is_empty() {
            return Some(title);
        }
    }

    // Fallback: use ListItemControl.Name if non-empty
    let fallback = clean_list_item_fallback(&item.name);
    if !fallback.is_empty() && !is_action_button(&fallback) {
        Some(fallback)
    } else {
        None
    }
}

/// Find the slice of nodes belonging to the sidebar, or fall back to the full slice.
fn sidebar_slice(nodes: &[UiNode]) -> &[UiNode] {
    for (i, n) in nodes.iter().enumerate() {
        if n.aid == "app-shell-sidebar" || n.name == "Chat history" || n.name == "聊天记录" {
            let root_depth = n.depth;
            let mut end = i + 1;
            while end < nodes.len() && nodes[end].depth > root_depth {
                end += 1;
            }
            return &nodes[i..end];
        }
    }
    nodes
}

/// Parse sidebar conversations from a flat UIA node walk.
pub fn parse_sidebar_nodes(all_nodes: &[UiNode]) -> Vec<ConversationGroup> {
    let nodes = sidebar_slice(all_nodes);
    let mut groups: Vec<ConversationGroup> = Vec::new();
    let mut current_section: Option<&'static str> = None;

    for (i, node) in nodes.iter().enumerate() {
        // Track section headers in Chat history: Pinned, Projects, Recents
        if node.kind == "TextControl" || node.kind == "ButtonControl" {
            match node.name.trim() {
                "Pinned" | "已固定" => current_section = Some("Pinned"),
                "Projects" | "项目" => current_section = Some("Projects"),
                "Recents" | "最近" => current_section = Some("Recents"),
                _ => {}
            }
        }

        if node.kind != "ListControl" {
            continue;
        }

        let list_depth = node.depth;

        // Case 1: Named project chat list ("Chats in ProjectAlpha", "xxx中的已安排任务")
        if let Some(project) = extract_project_list_name(&node.name) {
            let mut convs = Vec::new();
            let mut seen = HashSet::new();
            for j in (i + 1)..nodes.len() {
                let child = &nodes[j];
                if child.depth <= list_depth {
                    break;
                }
                if child.kind == "ListItemControl" && child.depth == list_depth + 1 {
                    if let Some(title) = extract_chat_from_list_item(nodes, j) {
                        if seen.insert(title.clone()) {
                            convs.push(title);
                        }
                    }
                }
            }
            if !convs.is_empty() {
                merge_group(&mut groups, &project, true, convs);
            }
            continue;
        }

        // Case 2: Unnamed ListControl under Pinned or Recents
        if node.name.trim().is_empty() {
            let Some(section) = current_section else {
                continue;
            };
            if section != "Pinned" && section != "Recents" {
                continue;
            }
            let mut convs = Vec::new();
            let mut seen = HashSet::new();
            for j in (i + 1)..nodes.len() {
                let child = &nodes[j];
                if child.depth <= list_depth {
                    break;
                }
                if child.kind == "ListItemControl" && child.depth == list_depth + 1 {
                    if let Some(title) = extract_chat_from_list_item(nodes, j) {
                        if seen.insert(title.clone()) {
                            convs.push(title);
                        }
                    }
                }
            }
            if !convs.is_empty() {
                merge_group(&mut groups, section, false, convs);
            }
        }
    }

    // Order: real Projects first, then Pinned, then Recents
    groups.sort_by_key(|g| {
        if g.is_project {
            0
        } else if g.project == "Pinned" {
            1
        } else {
            2
        }
    });

    groups
}

fn merge_group(
    groups: &mut Vec<ConversationGroup>,
    project: &str,
    is_project: bool,
    convs: Vec<String>,
) {
    if let Some(existing) = groups
        .iter_mut()
        .find(|g| g.project == project && g.is_project == is_project)
    {
        for c in convs {
            if !existing.conversations.contains(&c) {
                existing.conversations.push(c);
            }
        }
    } else {
        groups.push(ConversationGroup {
            project: project.to_string(),
            is_project,
            conversations: convs,
        });
    }
}

/// If the open thread appears inside a real project group in the sidebar,
/// return that project name.
pub fn infer_project_for_thread(groups: &[ConversationGroup], thread: &str) -> Option<String> {
    if thread.is_empty() {
        return None;
    }
    for g in groups {
        if g.is_project && g.conversations.iter().any(|c| c == thread) {
            return Some(g.project.clone());
        }
    }
    None
}

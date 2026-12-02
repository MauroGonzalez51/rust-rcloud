use crate::{
    log_warn,
    tui::utils::prelude::{TreeNodeGetBy, TreeNodeOperations, TreeNodeRef},
};

use ratatui::{
    prelude::{Modifier, Style, layout},
    widgets::{Block, BorderType, Borders, List, ListItem, Widget},
};

/// Narrower than this, the level above is dropped and only the current level
/// is shown.
const TWO_PANE_MIN_WIDTH: u16 = 70;

#[derive(Clone)]
pub struct TreeMenu<T: Clone + PartialEq + std::fmt::Display> {
    tree: TreeNodeRef<T>,
    pub selected: usize,
}

struct LayoutRects {
    current: layout::Rect,
    previous: Option<layout::Rect>,
}

impl<T: Clone + PartialEq + std::fmt::Display> TreeMenu<T> {
    pub fn new(tree: TreeNodeRef<T>) -> Self {
        Self { tree, selected: 0 }
    }

    /// Two panes (the level above beside the current one) when there is room,
    /// otherwise just the current level.
    fn layout(&self, area: &layout::Rect, has_parent: bool) -> LayoutRects {
        match has_parent && area.width >= TWO_PANE_MIN_WIDTH {
            true => {
                let rects = layout::Layout::default()
                    .direction(layout::Direction::Horizontal)
                    .constraints([
                        layout::Constraint::Percentage(40),
                        layout::Constraint::Percentage(60),
                    ])
                    .split(*area);

                LayoutRects {
                    previous: Some(rects[0]),
                    current: rects[1],
                }
            }
            false => LayoutRects {
                previous: None,
                current: *area,
            },
        }
    }

    pub fn navigate_down(&mut self, current: &mut TreeNodeRef<T>) {
        let len = current.borrow().children().len();

        if len > 0 {
            self.selected = (self.selected + 1) % len;
        }
    }

    pub fn navigate_up(&mut self, current: &mut TreeNodeRef<T>) {
        let len = current.borrow().children().len();

        if len > 0 {
            self.selected = (self.selected + len - 1) % len;
        }
    }

    pub fn navigate_left(&mut self, current: &mut TreeNodeRef<T>, state: &mut T) {
        let parent = { current.borrow().parent() };

        if let Some(new_parent) = parent {
            let new_selected = new_parent
                .borrow()
                .children()
                .iter()
                .position(|child| std::rc::Rc::ptr_eq(child, current))
                .unwrap_or(0);

            *current = new_parent;
            *state = current.borrow().value.clone();
            self.selected = new_selected;
        }
    }

    pub fn navigate_right(&mut self, current: &mut TreeNodeRef<T>, state: &mut T) -> Option<T> {
        let child = { current.borrow().children().get(self.selected).cloned() };

        if let Some(selected_node) = child {
            if !selected_node.borrow().children().is_empty() {
                *state = selected_node.borrow().value.clone();
                self.selected = 0;
                return None;
            }

            return Some(selected_node.borrow().value.clone());
        }

        None
    }
}

impl<T: Clone + PartialEq + std::fmt::Display> ratatui::widgets::StatefulWidget for TreeMenu<T> {
    type State = T;

    fn render(
        self,
        area: ratatui::prelude::Rect,
        buf: &mut ratatui::prelude::Buffer,
        state: &mut Self::State,
    ) {
        let Some(current) = self.tree.get(TreeNodeGetBy::Value(state.clone())) else {
            log_warn!("current node not found in tree");
            return;
        };

        let parent = current.borrow().parent();

        let current_idx_in_parent = parent.as_ref().and_then(|parent| {
            parent
                .borrow()
                .children()
                .iter()
                .position(|child| std::rc::Rc::ptr_eq(child, &current))
        });

        // The active selection is reverse video alone. The current group in
        // the level above is only bold, so it never reads as a second selection.
        let selected_style = Style::default().add_modifier(Modifier::REVERSED);
        let breadcrumb_style = Style::default().add_modifier(Modifier::BOLD);
        let border_style = Style::default().add_modifier(Modifier::DIM);

        let previous_items: Vec<ListItem> = parent
            .as_ref()
            .map(|parent| {
                parent
                    .borrow()
                    .children()
                    .iter()
                    .enumerate()
                    .map(|(idx, child)| {
                        let item = ListItem::new(format!("{}", child.borrow().value));

                        match Some(idx) == current_idx_in_parent {
                            true => item.style(breadcrumb_style),
                            false => item,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        let current_items: Vec<ListItem> = current
            .borrow()
            .children()
            .iter()
            .enumerate()
            .map(|(idx, child)| {
                let item = ListItem::new(format!("{}", child.borrow().value));

                match idx == self.selected {
                    true => item.style(selected_style),
                    false => item,
                }
            })
            .collect();

        let layout = self.layout(&area, parent.is_some());

        let current_title = match (&parent, layout.previous) {
            (Some(parent), None) => {
                format!(" {} > {} ", parent.borrow().value, current.borrow().value)
            }
            _ => format!(" {} ", current.borrow().value),
        };

        let pane = |title: String| {
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(border_style)
                .title(title)
        };

        if let (Some(previous_rect), Some(parent)) = (layout.previous, &parent) {
            let title = format!(" {} ", parent.borrow().value);

            Widget::render(
                List::new(previous_items).block(pane(title)),
                previous_rect,
                buf,
            );
        }

        Widget::render(
            List::new(current_items).block(pane(current_title)),
            layout.current,
            buf,
        );
    }
}

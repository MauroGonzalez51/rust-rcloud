use crate::{
    cli::context::CommandContext,
    log_debug, log_warn,
    prompts::is_cancelled,
    tui::{
        commands::{RootMenu, RootMenuVariant},
        execute,
        keys::{MenuAction, map_key},
        utils::prelude::{TreeNodeGetBy, TreeNodeOperations, TreeNodeRef},
        view,
        widgets::tree_menu::TreeMenu,
    },
    utils::logger,
};
use crossterm::{event, execute, terminal};
use ratatui::prelude::{CrosstermBackend, Terminal};
use std::io::{Write, stdout};

type Term = Terminal<CrosstermBackend<std::io::Stdout>>;

/// Puts the terminal in raw mode on the alternate screen.
fn enter() -> anyhow::Result<()> {
    terminal::enable_raw_mode()?;
    execute!(stdout(), terminal::EnterAlternateScreen)?;
    Ok(())
}

/// Gives the terminal back to the shell. Safe to call more than once.
fn leave() -> anyhow::Result<()> {
    terminal::disable_raw_mode()?;
    execute!(stdout(), terminal::LeaveAlternateScreen)?;
    Ok(())
}

/// Restores the terminal before the previous panic hook reports, so a crash
/// does not leave the shell in raw mode on the alternate screen.
fn restore_on_panic() {
    let previous = std::panic::take_hook();

    std::panic::set_hook(Box::new(move |info| {
        let _ = leave();
        previous(info);
    }));
}

/// Waits for Enter so the output of a command can be read before the menu
/// takes over the screen again.
fn wait_for_enter() {
    print!("\nPress Enter to return");
    let _ = stdout().flush();
    let _ = std::io::stdin().read_line(&mut String::new());
}

/// Runs the command behind a menu entry on the normal screen, then comes back.
///
/// A failing command is reported and returns to the menu; cancelling a prompt
/// returns at once. Neither ends the TUI.
fn run_action(
    terminal: &mut Term,
    context: &CommandContext,
    action: &RootMenu,
) -> anyhow::Result<()> {
    log_debug!("execute action: {:?}", action);

    leave()?;

    let pause = match execute::execute(context.clone(), action) {
        Ok(()) => true,
        Err(err) if is_cancelled(&err) => false,
        Err(err) => {
            logger().with_context(&err);
            true
        }
    };

    if pause {
        wait_for_enter();
    }

    enter()?;

    // The screen was drawn over, so make the next draw repaint every cell.
    terminal.clear()?;

    Ok(())
}

fn event_loop(terminal: &mut Term, context: &CommandContext) -> anyhow::Result<()> {
    let tree: TreeNodeRef<RootMenu> = RootMenu::Root(RootMenuVariant::Placeholder).into();
    let mut state = tree.borrow().value.clone();
    let mut menu = TreeMenu::new(tree.clone());

    loop {
        terminal.draw(|frame| view::draw(frame, &menu, &mut state))?;

        // Anything but a key press (a resize, say) just redraws.
        let event::Event::Key(key) = event::read()? else {
            continue;
        };

        if key.kind != event::KeyEventKind::Press {
            continue;
        }

        let Some(action) = map_key(&key, &context.config.tui.keys) else {
            continue;
        };

        let Some(mut current) = tree.get(TreeNodeGetBy::Value(state.clone())) else {
            log_warn!("current node not found for state {:?}", state);
            continue;
        };

        match action {
            MenuAction::Quit => break,
            MenuAction::BackOrQuit => {
                let nested = current.borrow().parent().is_some();

                match nested {
                    true => menu.navigate_left(&mut current, &mut state),
                    false => break,
                }
            }
            MenuAction::Back => menu.navigate_left(&mut current, &mut state),
            MenuAction::Up => menu.navigate_up(&mut current),
            MenuAction::Down => menu.navigate_down(&mut current),
            MenuAction::Open => {
                if let Some(entry) = menu.navigate_right(&mut current, &mut state) {
                    run_action(terminal, context, &entry)?;
                }
            }
        }
    }

    Ok(())
}

/// Runs the interactive menu until the user quits.
///
/// The terminal is restored on every way out: a normal quit, an error, and a
/// panic.
pub fn run_tui(context: CommandContext) -> anyhow::Result<()> {
    restore_on_panic();
    enter()?;

    let result = Terminal::new(CrosstermBackend::new(stdout()))
        .map_err(anyhow::Error::from)
        .and_then(|mut terminal| event_loop(&mut terminal, &context));

    let restored = leave();

    result.and(restored)
}

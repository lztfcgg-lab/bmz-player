use super::*;
use crate::app::{InputSource, PhysicalControl, SelectAction, W_KEYBOARD_DEVICE_ID};

fn browse_chart(app: &mut WinitApp) -> Client {
    let client = start(app);
    browse(app);
    app.ui.focused = true;
    assert!(app.select_ir_battle_source().is_some());
    client
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_a_picker_closes_the_pinned_battle_before_enter() {
    with_select_app(|mut app, _, _| {
        let mut client = browse_chart(&mut app);
        app.toggle_select_ir_battle();
        assert!(app.select.ir_battle.pinned);
        let other = Definition { folder: "other".into(), ..definition() };
        assert_eq!(edit(&mut app, &mut client, Edit::Register(other)), 2);
        assert!(app.select.ir_battle.active);

        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 3);
        assert_eq!(client.event().event, "folder.closed");
        // Enter on BATTLE OFF would start the old chart before the root is installed.
        app.apply_select_action(SelectAction::EnterOrPlay, None);
        assert!(!app.play_launch_busy());
        assert!(!app.select.ir_battle.active);
        assert!(!app.select.ir_battle.pinned);
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn replacing_a_picker_drops_the_battle_hold_and_pending_opponent() {
    with_select_app(|mut app, _, _| {
        let mut client = browse_chart(&mut app);
        let source = InputSource {
            device: W_KEYBOARD_DEVICE_ID,
            control: PhysicalControl::KeyboardKey("D".into()),
        };
        assert!(app.begin_select_ir_battle_hold(source, Some(SelectAction::ExitFolder)));
        // Simulate a held list with a replay worker still fetching the opponent.
        let (_sender, receiver) = std::sync::mpsc::channel();
        app.select.ir_battle.active = true;
        app.select.ir_battle.loading = true;
        app.select.ir_battle.pending = Some(receiver);
        let mut update = definition();
        update.items[0].kind = Kind::Action;
        assert_eq!(edit(&mut app, &mut client, Edit::Update(update)), 2);
        let battle = &app.select.ir_battle;
        assert!(!battle.active && !battle.loading);
        assert!(battle.pending.is_none());
        assert!(battle.hold_started_at.is_none() && battle.hold_control.is_none());
        assert!(battle.hold_short_action.is_none());
        finish_select_list_load(&mut app);
        assert_eq!(app.select.folder_stack.len(), 1);
        assert!(!app.play_launch_busy());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_a_folder_during_search_blocks_autoplay_before_refresh() {
    with_select_app(|mut app, _, _| {
        let mut client = browse_chart(&mut app);
        app.set_search_mode(true);
        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 2);
        assert_eq!(client.event().event, "folder.closed");
        app.apply_select_action(SelectAction::AutoplayFolder, None);
        assert!(app.select.autoplay_folder.is_none());
        assert!(!app.play_launch_busy());
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn disconnect_blocks_battle_and_autoplay_before_the_next_poll() {
    with_select_app(|mut app, _, _| {
        let client = browse_chart(&mut app);
        app.toggle_select_ir_battle();
        assert!(app.select.ir_battle.pinned);
        drop(client);
        app.apply_select_action(SelectAction::EnterOrPlay, None);
        assert!(!app.play_launch_busy());
        app.apply_select_action(SelectAction::AutoplayFolder, None);
        assert!(app.select.autoplay_folder.is_none());
        assert!(!app.play_launch_busy());
    });
}

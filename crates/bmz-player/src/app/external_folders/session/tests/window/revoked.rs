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
fn a_revoked_picker_is_busy_for_chart_queries_and_start_control_until_replaced() {
    use crate::app::start_control::{Action, Outcome};

    with_select_app(|mut app, _, _| {
        let mut client = browse_chart(&mut app);
        let (events, _rx) = crate::app::playback::channel();
        app.integrations.playback = Some(events);
        let hash = app.selected_chart_row().unwrap().score_sha256().unwrap();
        assert!(app.chart_query_snapshot(Query::Selected).is_ok());
        let request =
            |app: &mut WinitApp, action: Action| action.dispatch_for_test(app).try_recv().unwrap();
        assert_eq!(request(&mut app, Action::CanStart), Outcome::Available(true));

        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 2);
        assert_eq!(client.event().event, "folder.closed");
        assert!(app.select.list_loader.loading());
        assert!(matches!(app.chart_query_snapshot(Query::Selected), Err(QueryError::Busy)));
        assert!(app.chart_query_snapshot(Query::Lookup(hash)).is_ok());
        assert_eq!(request(&mut app, Action::CanStart), Outcome::Available(false));
        assert_eq!(request(&mut app, Action::Select(hash)), Outcome::Busy);
        assert_eq!(request(&mut app, Action::Play(AttemptId(1), hash)), Outcome::Busy);
        assert!(!app.play_launch_busy());
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert!(matches!(app.chart_query_snapshot(Query::Selected), Err(QueryError::Missing)));
        assert_eq!(request(&mut app, Action::CanStart), Outcome::Available(true));
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_a_picker_blocks_native_and_lr2_mixer_buttons_until_refresh() {
    with_select_app(|mut app, _, _| {
        let mut client = browse_chart(&mut app);
        let lr2_eq = bmz_render::skin::LR2_BUTTON_BASE + 29;
        let eq = app.boot.profile_config.audio_mix.mixer.eq_enabled;
        app.execute_select_skin_event(29, 1);
        assert_eq!(app.boot.profile_config.audio_mix.mixer.eq_enabled, !eq);

        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 2);
        assert_eq!(client.event().event, "folder.closed");
        // The return runs as a refresh, so the navigation lock alone cannot block these.
        assert!(!app.select_navigation_pending());
        assert!(app.select_skin_event_blocked());
        for event in [29, lr2_eq] {
            app.execute_select_skin_event(event, 1);
            assert_eq!(app.boot.profile_config.audio_mix.mixer.eq_enabled, !eq);
        }
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        app.execute_select_skin_event(lr2_eq, 1);
        assert_eq!(app.boot.profile_config.audio_mix.mixer.eq_enabled, eq);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_a_picker_blocks_scroll_and_chart_tools_while_the_old_rows_are_visible() {
    use winit::event::MouseScrollDelta;

    with_select_app(|mut app, _, _| {
        let mut client = browse_chart(&mut app);
        app.select.select_items.push(SelectItem::Chart(select_chart_row(99)));
        let first = app.select.selected_index;
        let wheel = MouseScrollDelta::LineDelta(0.0, -1.0);
        app.route_mouse_wheel(wheel);
        assert_ne!(app.select.selected_index, first);
        app.apply_select_scroll_slider(0.0);
        assert_eq!(app.select.selected_index, first);
        app.open_delete_score_dialog_for_selected();
        assert!(app.select.delete_score_dialog.take().is_some());
        app.select.slider_drag = SkinSliderDrag::Select(None);

        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 2);
        assert!(app.select.list_loader.loading());
        assert_eq!(app.select.slider_drag, SkinSliderDrag::Idle);
        app.route_mouse_wheel(wheel);
        assert_eq!(app.select.selected_index, first);
        app.apply_select_scroll_slider(1.0);
        assert_eq!(app.select.selected_index, first);
        app.select.select_analog_scroll_buffer =
            app.boot.profile_config.input.analog_ticks_per_scroll.max(1) as i32;
        app.advance_select_analog_scroll();
        assert_eq!(app.select.selected_index, first);
        assert!(app.selected_chart_row().is_none());
        app.open_delete_score_dialog_for_selected();
        assert!(app.select.delete_score_dialog.is_none());
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
    });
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

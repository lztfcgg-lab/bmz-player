use super::*;
use crate::input::keyboard::Stroke;
use winit::event::ElementState;
use winit::keyboard::{KeyCode, PhysicalKey};

fn listen_for_e1(app: &mut WinitApp) {
    app.open_key_config_from_select();
    finish_select_list_load(app);
    // Common / Select, then the primary E1 binding.
    for _ in 0..2 {
        app.move_selection(SelectMove::Next);
        app.enter_or_play_selected();
        finish_select_list_load(app);
    }
    assert!(app.select.key_config_edit.as_ref().unwrap().listening);
}

fn down_key() -> Stroke {
    Stroke {
        physical_key: PhysicalKey::Code(KeyCode::ArrowDown),
        state: ElementState::Pressed,
        repeat: false,
        timestamp: DeviceTimestamp::MonotonicNs(monotonic_timestamp_ns()),
        text: None,
        native: false,
    }
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn disconnect_leaves_no_key_listener_on_the_root_list() {
    with_select_app(|mut app, _, _| {
        let client = start(&mut app);
        listen_for_e1(&mut app);
        let bindings = app.boot.profile_config.input.ui.bindings.clone();
        drop(client);
        app.poll_select_list();
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert!(app.select.key_config_edit.is_none());
        assert!(!app.prepare_keyboard(&down_key(), false));
        assert_eq!(app.boot.profile_config.input.ui.bindings, bindings);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn a_key_received_after_disconnect_cannot_commit_before_the_next_poll() {
    with_select_app(|mut app, _, _| {
        let client = start(&mut app);
        listen_for_e1(&mut app);
        let bindings = app.boot.profile_config.input.ui.bindings.clone();
        drop(client);
        assert!(app.prepare_keyboard(&down_key(), false));
        assert!(app.select.key_config_edit.is_none());
        assert_eq!(app.boot.profile_config.input.ui.bindings, bindings);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn removing_the_current_folder_stops_key_capture_before_the_root_loads() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        listen_for_e1(&mut app);
        let bindings = app.boot.profile_config.input.ui.bindings.clone();

        let other = Definition { folder: "other".into(), ..definition() };
        assert_eq!(edit(&mut app, &mut client, Edit::Register(other)), 2);
        assert_eq!(edit(&mut app, &mut client, Edit::Remove("other".into())), 3);
        assert!(app.select.key_config_edit.as_ref().unwrap().listening);
        assert!(client.outgoing.is_empty());

        assert_eq!(edit(&mut app, &mut client, Edit::Remove("tool".into())), 4);
        let closed = client.event();
        assert_eq!(closed.event, "folder.closed");
        assert_eq!((closed.focus.folder.as_str(), closed.focus.revision), ("tool", 1));
        // The old binding row is still visible until the worker completes.
        assert!(in_settings_stack(&app.select.folder_stack));
        assert!(app.select.list_loader.loading());
        assert!(app.select.key_config_edit.is_none());
        app.enter_or_play_selected();
        app.set_session_mode(SessionMode::Autoplay);
        app.execute_select_skin_event(15, 1);
        assert_eq!(app.select.session_mode, SessionMode::Autoplay);
        let index = app.select.selected_index;
        app.handle_select_row_click(0, winit::event::MouseButton::Left);
        assert_eq!(app.select.selected_index, index);
        assert!(app.select.key_config_edit.is_none());
        assert!(!app.prepare_keyboard(&down_key(), false));
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());
        assert_eq!(app.boot.profile_config.input.ui.bindings, bindings);
        assert!(app.external_folder_catalog().is_some());
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn opening_key_config_cannot_start_the_previous_browse_chart() {
    with_select_app(|mut app, _, _| {
        let client = start(&mut app);
        browse(&mut app);
        let stack = app.select.folder_stack.clone();
        let index = app.select.selected_index;

        // The worker has not installed the settings rows yet.
        app.execute_select_skin_event(13, 1);
        for event in [15, 16, 315] {
            app.execute_select_skin_event(event, 1);
            assert!(!app.play_launch_busy());
        }
        assert!(app.select_navigation_pending());
        assert_eq!(app.select.folder_stack, stack);
        assert_eq!(app.select.selected_index, index);
        assert!(client.outgoing.is_empty());

        finish_select_list_load(&mut app);
        assert!(in_settings_stack(&app.select.folder_stack));
        assert!(matches!(app.select.select_items[0], SelectItem::SettingsBack));
        app.exit_folder();
        finish_select_list_load(&mut app);
        assert_eq!(app.select.folder_stack, stack);
        assert_eq!(app.select.selected_index, index);
        assert!(app.selected_chart_row().is_some());
    });
}

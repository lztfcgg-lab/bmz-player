use super::*;
use crate::input::keyboard::Stroke;
use winit::event::ElementState;
use winit::keyboard::{KeyCode, PhysicalKey};

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn disconnect_leaves_no_key_listener_on_the_root_list() {
    with_select_app(|mut app, _, _| {
        let client = start(&mut app);
        app.open_key_config_from_select();
        finish_select_list_load(&mut app);
        // Common / Select, then the primary E1 binding.
        for _ in 0..2 {
            app.move_selection(SelectMove::Next);
            app.enter_or_play_selected();
            finish_select_list_load(&mut app);
        }
        assert!(app.select.key_config_edit.as_ref().unwrap().listening);
        let bindings = app.boot.profile_config.input.ui.bindings.clone();
        drop(client);
        app.poll_select_list();
        finish_select_list_load(&mut app);
        assert!(app.select.folder_stack.is_empty());

        let down = Stroke {
            physical_key: PhysicalKey::Code(KeyCode::ArrowDown),
            state: ElementState::Pressed,
            repeat: false,
            timestamp: DeviceTimestamp::MonotonicNs(monotonic_timestamp_ns()),
            text: None,
            native: false,
        };
        assert!(app.select.key_config_edit.is_none());
        assert!(!app.prepare_keyboard(&down, false));
        assert_eq!(app.boot.profile_config.input.ui.bindings, bindings);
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

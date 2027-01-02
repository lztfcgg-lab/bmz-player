use super::*;

fn delete_action() -> Entry {
    Entry { kind: Kind::Action, item: "delete".into(), title: Some("Delete".into()), sha256: None }
}

fn check_move_before_redraw(
    app: &mut WinitApp,
    client: &mut Client,
    update: Definition,
    movement: SelectMove,
    target: &str,
) {
    assert_eq!(edit(app, client, Edit::Update(update)), 2);
    assert_eq!(client.event().focus.item, "pick");
    app.move_selection(movement);
    app.enter_or_play_selected();
    app.poll_external_folders();
    let changed = client.event();
    assert_eq!(changed.event, "folder.selection_changed");
    assert_eq!((changed.focus.item.as_str(), changed.focus.revision), (target, 2));
    assert!(client.outgoing.is_empty(), "confirmed before showing the new menu");

    let buffered = DeviceTimestamp::MonotonicNs(monotonic_timestamp_ns());
    app.render_current_scene(None);
    assert!(app.select_navigation_blocks_buffered_input(buffered));
    app.enter_or_play_selected();
    let activated = client.event();
    assert_eq!(activated.event, "folder.activated");
    assert_eq!((activated.focus.item.as_str(), activated.focus.revision), (target, 2));
    assert!(client.outgoing.is_empty());
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn moving_after_a_menu_reorder_requires_a_new_frame_to_confirm() {
    with_select_app(|mut app, _, _| {
        let menu = || {
            let mut def = three_items();
            def.items[2] = delete_action();
            def
        };
        let mut client = start_with_menu(&mut app, menu());
        // Down from pick led to reset on screen. It now leads to the unchanged delete row.
        let mut update = menu();
        update.items.swap(0, 1);
        check_move_before_redraw(&mut app, &mut client, update, SelectMove::Next, "delete");
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn wrapping_after_a_menu_shrinks_requires_a_new_frame_to_confirm() {
    with_select_app(|mut app, _, _| {
        let mut client = start_with_menu(&mut app, three_items());
        // Up from pick wrapped to the tips label. Removing it makes reset the last row.
        let mut update = three_items();
        update.items.truncate(2);
        check_move_before_redraw(&mut app, &mut client, update, SelectMove::Previous, "reset");
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn replacing_an_unselected_action_discards_buffered_navigation() {
    with_select_app(|mut app, _, _| {
        let mut client = start_with_menu(&mut app, three_items());
        let mut update = three_items();
        update.items[1] = delete_action();
        assert_eq!(edit(&mut app, &mut client, Edit::Update(update)), 2);
        assert_eq!(client.event().focus.item, "pick");
        // A queued Down and Enter would have targeted reset before this frame.
        let buffered = DeviceTimestamp::MonotonicNs(monotonic_timestamp_ns());
        app.render_current_scene(None);
        assert!(app.select_navigation_blocks_buffered_input(buffered));
        assert!(client.outgoing.is_empty());
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn moving_after_a_label_text_update_allows_immediate_confirmation() {
    with_select_app(|mut app, _, _| {
        let mut client = start_with_menu(&mut app, three_items());
        let mut update = three_items();
        update.items[2].title = Some("Waiting".into());
        assert_eq!(edit(&mut app, &mut client, Edit::Update(update)), 2);
        assert_eq!(client.event().focus.item, "pick");
        app.move_selection(SelectMove::Next);
        app.enter_or_play_selected();
        for expected in ["folder.selection_changed", "folder.activated"] {
            let event = client.event();
            assert_eq!(event.event, expected);
            assert_eq!((event.focus.item.as_str(), event.focus.revision), ("reset", 2));
        }
        assert!(client.outgoing.is_empty());
    });
}

use super::*;

fn recreate_picker(app: &mut WinitApp, client: &mut Client, interrupted: Definition) {
    // Deliver both edits without polling the list worker between them.
    for (revision, menu) in [(2, interrupted), (3, definition())] {
        let mut reply = client.send_edit(Edit::Update(menu));
        app.poll_external_folders();
        client.deliver_reply();
        assert_eq!(reply.try_recv(), Ok(Ok(revision)));
    }
}

fn expect_menu(app: &mut WinitApp, client: &mut Client) {
    app.poll_select_list();
    finish_select_list_load(app);
    assert_eq!(app.select.folder_stack.len(), 1);
    let changed = client.event();
    assert_eq!(changed.event, "folder.selection_changed");
    assert_eq!((changed.focus.item.as_str(), changed.focus.revision), ("pick", 3));
    assert!(client.outgoing.is_empty());

    // A fresh confirmation should open the new picker at its roots.
    app.render_current_scene(None);
    app.enter_or_play_selected();
    finish_select_list_load(app);
    assert_eq!(app.select.folder_stack.len(), 2);
    assert!(client.outgoing.is_empty());
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn recreating_a_picker_during_search_revokes_the_previous_chart() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        browse(&mut app);
        app.set_search_mode(true);
        let mut removed = definition();
        removed.items.remove(0);
        recreate_picker(&mut app, &mut client, removed);
        app.set_search_mode(false);
        // Confirm before the next frame can replace the old chart list.
        app.enter_or_play_selected();
        expect_menu(&mut app, &mut client);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn changing_a_picker_to_an_action_and_back_revokes_the_previous_chart() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        browse(&mut app);
        app.select.select_option_panel = 1;
        let mut changed = definition();
        changed.items[0].kind = Kind::Action;
        recreate_picker(&mut app, &mut client, changed);
        app.select.select_option_panel = 0;
        app.enter_or_play_selected();
        expect_menu(&mut app, &mut client);
    });
}

#[test]
#[ignore = "requires an isolated Winit event loop and offscreen GPU; run alone with --ignored"]
fn a_pending_entry_cannot_open_a_recreated_picker() {
    with_select_app(|mut app, _, _| {
        let mut client = start(&mut app);
        app.enter_or_play_selected();
        assert!(app.select_navigation_pending());
        let mut removed = definition();
        removed.items.remove(0);
        recreate_picker(&mut app, &mut client, removed);
        expect_menu(&mut app, &mut client);
    });
}

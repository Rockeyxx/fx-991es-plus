use eframe::egui;
use fx991es_core::assets::{AssetsManifest, KeyEntry, Rect};
use fx991es_ui::ui::{
    build_viewport, compute_fit_rect, fixed_window_size, hit_test_key, map_egui_key_to_matrix,
    map_text_char_to_matrix, pointer_key_events, scale_rect,
};

fn primary(x: f32, y: f32, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: egui::pos2(x, y),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn one_key() -> Vec<KeyEntry> {
    vec![sample_key(
        "[1]",
        1,
        1,
        Rect {
            x: 41,
            y: 662,
            w: 64,
            h: 46,
        },
    )]
}

#[test]
fn tap_with_press_and_release_in_one_frame_sends_both() {
    let fit = egui::Rect::from_min_size(egui::pos2(10.0, 0.0), egui::vec2(405.0, 816.0));
    let events = [primary(60.0, 680.0, true), primary(60.0, 680.0, false)];
    let (sent, active) = pointer_key_events(&one_key(), fit, 1.0, &events, None);
    assert_eq!(sent, vec![(1, 1, true), (1, 1, false)]);
    assert_eq!(active, None);
}

#[test]
fn held_press_stays_active_until_release_frame() {
    let fit = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(810.0, 1632.0));
    let (sent, active) =
        pointer_key_events(&one_key(), fit, 2.0, &[primary(100.0, 1370.0, true)], None);
    assert_eq!(sent, vec![(1, 1, true)]);
    assert_eq!(active, Some(0));
    let (sent, active) =
        pointer_key_events(&one_key(), fit, 2.0, &[primary(5.0, 5.0, false)], active);
    assert_eq!(sent, vec![(1, 1, false)]);
    assert_eq!(active, None);
}

#[test]
fn press_outside_keys_and_secondary_button_send_nothing() {
    let fit = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(405.0, 816.0));
    let secondary = egui::Event::PointerButton {
        pos: egui::pos2(60.0, 680.0),
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    let (sent, active) = pointer_key_events(
        &one_key(),
        fit,
        1.0,
        &[primary(5.0, 5.0, true), secondary],
        None,
    );
    assert!(sent.is_empty());
    assert_eq!(active, None);
}

fn sample_key(name: &str, ko: u8, ki: u8, rect: Rect) -> KeyEntry {
    KeyEntry {
        name: name.to_string(),
        ko,
        ki,
        vk: 0,
        normal_bmp: "skin/key_00_n.bmp".to_string(),
        pressed_bmp: "skin/key_00_p.bmp".to_string(),
        rect,
    }
}

#[test]
fn hit_test_key_matches_key_rectangle_and_ignores_gaps() {
    let keys = vec![
        sample_key(
            "[1]",
            1,
            1,
            Rect {
                x: 41,
                y: 662,
                w: 64,
                h: 46,
            },
        ),
        sample_key(
            "[=]",
            1,
            64,
            Rect {
                x: 301,
                y: 719,
                w: 64,
                h: 46,
            },
        ),
    ];
    assert_eq!(hit_test_key(&keys, 50.0, 680.0), Some(0));
    assert_eq!(hit_test_key(&keys, 320.0, 740.0), Some(1));
    assert_eq!(hit_test_key(&keys, 10.0, 10.0), None);
}

#[test]
fn keyboard_mappings_separate_shift_alpha_from_pc_shift() {
    assert_eq!(map_text_char_to_matrix('1'), Some((1, 1)));
    assert_eq!(map_text_char_to_matrix('+'), Some((1, 8)));
    assert_eq!(map_text_char_to_matrix('2'), Some((1, 2)));
    assert_eq!(map_text_char_to_matrix('*'), Some((2, 8)));
    assert_eq!(map_text_char_to_matrix('('), Some((8, 4)));
    assert_eq!(map_text_char_to_matrix(')'), Some((8, 8)));
    assert_eq!(map_text_char_to_matrix('^'), Some((32, 8)));
    assert_eq!(map_text_char_to_matrix('='), Some((1, 64)));
    assert_eq!(map_egui_key_to_matrix(egui::Key::Enter), Some((1, 64)));
    assert_eq!(map_egui_key_to_matrix(egui::Key::Backspace), Some((4, 8)));
    assert_eq!(map_egui_key_to_matrix(egui::Key::Escape), Some((4, 16)));
    assert_eq!(map_egui_key_to_matrix(egui::Key::F1), Some((128, 1)));
    assert_eq!(map_egui_key_to_matrix(egui::Key::Tab), Some((128, 1)));
    assert_eq!(map_egui_key_to_matrix(egui::Key::F2), Some((128, 2)));
}

#[test]
fn fit_rect_preserves_calculator_aspect_ratio() {
    let avail = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(810.0, 816.0));
    let fit = compute_fit_rect(avail, 405.0, 816.0);
    assert!((fit.width() - 405.0).abs() < 1e-3);
    assert!((fit.height() - 816.0).abs() < 1e-3);
    let r = scale_rect(
        fit,
        1.0,
        Rect {
            x: 58,
            y: 144,
            w: 288,
            h: 93,
        },
    );
    assert!((r.left() - (fit.left() + 58.0)).abs() < 1e-3);
}

#[test]
fn fixed_window_size_and_viewport_lock_calculator_dimensions() {
    let manifest = AssetsManifest {
        rom_sha256: String::new(),
        face_bmp: "skin/face_l.bmp".to_string(),
        face_width: 405,
        face_height: 816,
        display_pos: Rect {
            x: 58,
            y: 144,
            w: 288,
            h: 93,
        },
        symbol_pos: Rect {
            x: 58,
            y: 132,
            w: 288,
            h: 12,
        },
        keys: Vec::new(),
    };
    assert_eq!(fixed_window_size(&manifest), [405.0, 816.0]);
    let vp = build_viewport(&manifest, None);
    let expected = Some(egui::vec2(405.0, 816.0));
    assert_eq!(vp.resizable, Some(false));
    assert_eq!(vp.maximize_button, Some(false));
    assert_eq!(vp.inner_size, expected);
    assert_eq!(vp.min_inner_size, expected);
    assert_eq!(vp.max_inner_size, expected);
}

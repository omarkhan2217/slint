// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0

//! Not for the PR. Only for the verify branch, as `internal/renderers/software/tests/elide_clip_dump.rs`.
//!
//! Draws texts with the existing `clip` and `elide` in many boxes, through both text layouts, and
//! writes one line per picture with a hash of its pixels to the file named by `ELIDE_DUMP`.
//! It only uses what upstream has, so it runs on upstream and on the branch. The two files have to be equal.

use i_slint_core::graphics::{BitmapFont, BitmapGlyph, BitmapGlyphs, OwnedStorage};
use i_slint_core::items::{TextHorizontalAlignment, TextOverflow, TextWrap};
use i_slint_core::shared_pointer::SharedPtr;
use slint::platform::software_renderer::RepaintBufferType;
use slint::platform::WindowAdapter;
use slint::{ComponentHandle, Rgb8Pixel};
use std::fmt::Write;
use std::hash::{DefaultHasher, Hasher};

mod common;

const WIDTH: usize = 120;
const HEIGHT: usize = 64;

slint::slint! {
    #[edition = "1.20"]
    export component App inherits Window {
        in property <string> text;
        in property <string> family;
        in property <length> text-width;
        in property <length> text-height;
        in property <TextOverflow> overflow;
        in property <TextWrap> wrap;
        in property <TextHorizontalAlignment> alignment;
        in property <int> max-lines;
        background: black;
        Text {
            x: 2px;
            y: 2px;
            width: root.text-width;
            height: root.text-height;
            text: root.text;
            overflow: root.overflow;
            wrap: root.wrap;
            horizontal-alignment: root.alignment;
            max-lines: root.max-lines;
            font-family: root.family;
            font-size: 12px;
            color: white;
        }
    }
}

fn bitmap_font() -> SharedPtr<BitmapFont<OwnedStorage>> {
    let glyph = |index: usize| BitmapGlyph::<OwnedStorage> {
        x: 0,
        y: 0,
        width: 5,
        height: 7,
        x_advance: 6 << 6,
        data: (0..35).map(|pixel| ((index * 37 + pixel * 11) % 256) as u8).collect(),
    };
    let characters: Vec<char> = (' '..='~').chain(['\u{301}', '…']).collect();
    SharedPtr::new(BitmapFont::<OwnedStorage> {
        family_name: b"Bitmap".to_vec(),
        units_per_em: 12.,
        ascent: 10.,
        descent: -3.,
        x_height: 5.,
        cap_height: 7.,
        glyphs: vec![BitmapGlyphs::<OwnedStorage> {
            pixel_size: 12,
            glyph_data: (0..=characters.len()).map(glyph).collect(),
        }],
        character_map: characters,
        weight: 400,
        italic: false,
        sdf: false,
    })
}

#[test]
fn dump() {
    let Some(path) = std::env::var_os("ELIDE_DUMP") else { return };
    let window = common::setup(WIDTH as u32, HEIGHT as u32);
    let font = bitmap_font();
    window.renderer().register_shared_bitmap_font(&font);
    let app = App::new().unwrap();
    app.show().unwrap();

    let texts = [
        "Fits",
        "The quick brown fox jumps over the lazy dog",
        "Trailing spaces   ",
        "AVAVAVAV To. Wa. office affine waffle => <=>",
        "One long first line\nTwo\nThree is long again\nFour",
        "a\tb\tc\td\te\tf\tg\th",
        "q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}q\u{301}",
        "\u{5d0}\u{5d1}\u{5d2} \u{5d3}\u{5d4}\u{5d5} \u{5d6}\u{5d7}\u{5d8} \u{5d9}\u{5db}\u{5dc} \u{5de} ",
        "\u{200f}ALPHA\u{200f} BETA\u{200f} gamma delta\u{200f} EPSILON\u{200f} ZETA",
        "alpha beta \u{2067}GAMMA\u{200f} DELTA\u{2069} epsilon zeta",
        "\u{200f}one\ttwo\tthree\tfour\tfive",
    ];
    let mut dump = String::new();
    let (mut pictures, mut inked) = (0, 0);
    for family in ["", "Bitmap"] {
        app.set_family(family.into());
        for (index, text) in texts.iter().enumerate() {
            app.set_text((*text).into());
            for overflow in [TextOverflow::Clip, TextOverflow::Elide] {
                app.set_overflow(overflow);
                for wrap in [TextWrap::NoWrap, TextWrap::WordWrap, TextWrap::CharWrap] {
                    app.set_wrap(wrap);
                    for alignment in [
                        TextHorizontalAlignment::Left,
                        TextHorizontalAlignment::Center,
                        TextHorizontalAlignment::Right,
                    ] {
                        app.set_alignment(alignment);
                        for (height, max_lines) in
                            [(10., 0), (18., 0), (34., 0), (58., 0), (58., 2)]
                        {
                            app.set_text_height(height);
                            app.set_max_lines(max_lines);
                            for width in [4., 11., 17.5, 30., 47.25, 61., 83., 112.] {
                                app.set_text_width(width);
                                window.request_redraw();
                                let mut buffer = vec![Rgb8Pixel::default(); WIDTH * HEIGHT];
                                assert!(window.draw_if_needed(|renderer| {
                                    renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
                                    renderer.render(&mut buffer, WIDTH);
                                }));
                                let ink = buffer.iter().filter(|pixel| pixel.r > 0).count();
                                let mut hasher = DefaultHasher::new();
                                buffer
                                    .iter()
                                    .for_each(|pixel| hasher.write(&[pixel.r, pixel.g, pixel.b]));
                                writeln!(
                                    dump,
                                    "font={family:?} text={index} {overflow:?} {wrap:?} {alignment:?} \
                                     height={height} max-lines={max_lines} width={width} \
                                     ink={ink} hash={:016x}",
                                    hasher.finish()
                                )
                                .unwrap();
                                pictures += 1;
                                inked += (ink > 0) as usize;
                            }
                        }
                    }
                }
            }
        }
    }
    // Guards against a dump of empty pictures.
    assert!(inked * 10 > pictures * 8, "only {inked} of {pictures} pictures show something");
    std::fs::write(path, dump).unwrap();
}

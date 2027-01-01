//! A printable A4 sheet. Each card identifies its role and kit after cutting.
//! No links, scripts, external fonts or network resources.
use crate::{Error, Result};
use image::Luma;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use qrcode::{EcLevel, QrCode};
use zeroize::Zeroizing;

const REGULAR: Name = Name(b"R");
const BOLD: Name = Name(b"B");
const SERIF: Name = Name(b"S");
const IMAGES: [Name; 4] = [Name(b"Q0"), Name(b"Q1"), Name(b"Q2"), Name(b"Q3")];

fn line(c: &mut Content, face: Name, size: f32, x: f32, y: f32, text: &str) {
    c.begin_text()
        .set_font(face, size)
        .next_line(x, y)
        .show(Str(text.as_bytes()))
        .end_text();
}

fn ink(c: &mut Content) {
    c.set_fill_rgb(0.075, 0.106, 0.20);
}

fn flower(c: &mut Content, x: f32, y: f32) {
    c.save_state().transform([1., 0., 0., 1., x, y]);
    for _ in 0..4 {
        c.move_to(0.8, 0.8)
            .cubic_to(2.3, -1., 8., 4., 6., 6.)
            .cubic_to(4., 8., -1., 2.3, 0.8, 0.8)
            .fill_nonzero();
        c.transform([0., 1., -1., 0., 0., 0.]);
    }
    c.restore_state();
}

pub(crate) fn print_sheet(id: &str, cards: &[Zeroizing<String>]) -> Result<Zeroizing<Vec<u8>>> {
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let page_id = Ref::new(3);
    let content = Ref::new(4);
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids([page_id]).count(1);
    let mut page = pdf.page(page_id);
    page.parent(tree)
        .media_box(Rect::new(0., 0., 595., 842.))
        .contents(content);
    {
        let mut resources = page.resources();
        resources
            .fonts()
            .pair(REGULAR, Ref::new(5))
            .pair(BOLD, Ref::new(6))
            .pair(SERIF, Ref::new(7));
        let mut images = resources.x_objects();
        for (i, name) in IMAGES.iter().enumerate() {
            images.pair(*name, Ref::new(8 + i as i32));
        }
    }
    page.finish();
    pdf.type1_font(Ref::new(5)).base_font(Name(b"Helvetica"));
    pdf.type1_font(Ref::new(6))
        .base_font(Name(b"Helvetica-Bold"));
    pdf.type1_font(Ref::new(7)).base_font(Name(b"Times-Roman"));

    let mut c = Content::new();
    ink(&mut c);
    flower(&mut c, 39., 798.);
    line(&mut c, SERIF, 23., 53., 791., "Pusaka");
    line(&mut c, BOLD, 8., 441., 796., "PARANO1D   /   PRACTICE");
    line(
        &mut c,
        REGULAR,
        10.,
        32.,
        769.,
        "Cut along the outlines. Keep the owner card separate. Give each contact one card.",
    );
    let short = id[..10].to_ascii_uppercase();
    for (i, card) in cards.iter().enumerate() {
        // One unfiltered grayscale sample per module keeps edges sharp.
        let code = QrCode::with_error_correction_level(card.as_bytes(), EcLevel::M)
            .map_err(|_| Error::Image)?;
        let pixels = code
            .render::<Luma<u8>>()
            .quiet_zone(true)
            .module_dimensions(1, 1)
            .build();
        let mut image = pdf.image_xobject(Ref::new(8 + i as i32), pixels.as_raw());
        image
            .width(pixels.width() as i32)
            .height(pixels.height() as i32)
            .bits_per_component(8)
            .interpolate(false);
        image.color_space().device_gray();
        image.finish();

        let x = 32. + (i % 2) as f32 * 273.;
        let y = 430. - (i / 2) as f32 * 338.;
        c.save_state().transform([1., 0., 0., 1., x, y]);
        c.set_stroke_rgb(0.61, 0.63, 0.62)
            .set_line_width(0.6)
            .rect(0., 0., 258., 323.)
            .stroke();
        if i == 0 {
            c.set_fill_rgb(0.98, 0.936, 0.875);
        } else {
            c.set_fill_rgb(0.904, 0.953, 0.921);
        }
        c.rect(0.5, 262., 257., 60.5).fill_nonzero();
        ink(&mut c);
        flower(&mut c, 22., 305.);
        line(&mut c, BOLD, 8., 34., 302., "PUSAKA   /   PRACTICE");
        let role = if i == 0 {
            "Owner card".to_string()
        } else {
            format!("Contact {i} of 3")
        };
        line(&mut c, SERIF, 23., 16., 274., &role);
        line(&mut c, BOLD, 7., 181., 286., "KIT ID");
        line(&mut c, REGULAR, 8.5, 181., 274., &short);
        c.save_state()
            .transform([192., 0., 0., 192., 33., 65.])
            .x_object(IMAGES[i])
            .restore_state();
        c.set_stroke_rgb(0.83, 0.85, 0.84)
            .move_to(16., 62.)
            .line_to(242., 62.)
            .stroke();
        if i == 0 {
            line(&mut c, BOLD, 10., 16., 44., "Keep this card with you.");
            line(
                &mut c,
                REGULAR,
                9.,
                16.,
                29.,
                "Scan it with any two different contact cards.",
            );
            line(
                &mut c,
                REGULAR,
                9.,
                16.,
                16.,
                "Save contract updates separately.",
            );
        } else {
            line(&mut c, BOLD, 10., 16., 44., "Keep this card private.");
            line(
                &mut c,
                REGULAR,
                9.,
                16.,
                29.,
                "Use it with the owner card and one other contact.",
            );
            line(
                &mut c,
                REGULAR,
                9.,
                16.,
                16.,
                "This card gives you no inheritance rights.",
            );
        }
        c.restore_state();
    }
    ink(&mut c);
    line(
        &mut c,
        BOLD,
        9.,
        32.,
        62.,
        "Practice wallet only. Never send funds to these addresses.",
    );
    line(&mut c,REGULAR,9.,32.,46.,"This sheet contains a complete recovery set. Keep it private and remove extra copies after the exercise.");
    pdf.stream(content, &c.finish());
    Ok(Zeroizing::new(pdf.finish()))
}

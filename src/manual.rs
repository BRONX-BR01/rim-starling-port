//! Manual de Campo LOCCENT (`FieldManualItem` + `ClientBridge.openManual`): o original abre a tela
//! de livro do vanilla (`BookViewScreen`) com as 15 paginas `manual.rim.page.N`. Aqui e a tela do
//! proprio mod com o mesmo desenho: o fundo `textures/gui/book.png`, o "Pagina N de 15", o texto
//! quebrado na largura do livro (114) e os botoes de virar pagina e "Concluido".

use std::sync::atomic::{AtomicI32, Ordering};

use mod_api::client::widgets::{Button, ButtonSprites};
use mod_api::{ClientHost, ScreenInitPostEvent, ScreenRenderBackgroundEvent, Text};

pub const PAGES: i32 = 15;
pub const SCREEN: &str = "rim";

static PAGE: AtomicI32 = AtomicI32::new(0);

/// Abre o manual na primeira pagina (`BookViewScreen` sempre comeca na 0).
pub fn open(host: &mut dyn ClientHost) {
    PAGE.store(0, Ordering::Relaxed);
    host.mod_screen_open(SCREEN);
}

fn left(width: f32) -> f32 {
    ((width - 192.0) / 2.0).floor()
}

/// `BookViewScreen.init`: Concluido embaixo e as setas de pagina (23 x 13).
pub fn init(host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
    if host.mod_screen() != Some(SCREEN) {
        return;
    }
    let width = event.screen.rect[2];
    let x = left(width);
    event.widgets.add_button(Button::new([width / 2.0 - 100.0, 196.0, 200.0, 20.0], Text::translate("gui.done", vec![]), |_s, host| {
        host.close_screen();
    }));
    let mut back = ButtonSprites::new("widget/page_backward");
    back.highlighted = Some("widget/page_backward_highlighted".into());
    let mut fwd = ButtonSprites::new("widget/page_forward");
    fwd.highlighted = Some("widget/page_forward_highlighted".into());
    event.widgets.add_button(
        Button::new([x + 43.0, 159.0, 23.0, 13.0], Text::literal(""), |_s, _host| {
            let p = PAGE.load(Ordering::Relaxed);
            if p > 0 {
                PAGE.store(p - 1, Ordering::Relaxed);
            }
        })
        .sprites(back),
    );
    event.widgets.add_button(
        Button::new([x + 116.0, 159.0, 23.0, 13.0], Text::literal(""), |_s, _host| {
            let p = PAGE.load(Ordering::Relaxed);
            if p < PAGES - 1 {
                PAGE.store(p + 1, Ordering::Relaxed);
            }
        })
        .sprites(fwd),
    );
}

/// `BookViewScreen.extractRenderState`: o livro, o indicador e o texto da pagina.
pub fn background(host: &dyn ClientHost, event: &mut ScreenRenderBackgroundEvent<'_>) {
    if host.mod_screen() != Some(SCREEN) {
        return;
    }
    let width = event.screen.rect[2];
    let x = left(width);
    let page = PAGE.load(Ordering::Relaxed).clamp(0, PAGES - 1);
    let indicator = Text::translate("book.pageIndicator", vec![Text::literal(&(page + 1).to_string()), Text::literal(&PAGES.to_string())]);
    let body = Text::translate(&format!("manual.rim.page.{page}"), vec![]);
    let _ = event.draw.draw_gui(&mut |c| {
        if let Ok(id) = mod_api::Identifier::parse("minecraft:textures/gui/book.png") {
            let _ = c.texture(&id, [x, 2.0, 192.0, 192.0], mod_api::GuiBlitRegion { uv: [0.0, 0.0], src: [192, 192], tex: [256, 256] }, 0xFFFF_FFFF);
        }
        let _ = c.text_with_word_wrap(&indicator, [x + 36.0, 18.0], mod_api::TextLayoutSpec::new(114.0, mod_api::TextAlign::Right, 1.0), 0xFF00_0000, false);
        let _ = c.text_with_word_wrap(&body, [x + 36.0, 32.0], mod_api::TextLayoutSpec::new(114.0, mod_api::TextAlign::Left, 1.0), 0xFF00_0000, false);
        Ok(())
    });
}

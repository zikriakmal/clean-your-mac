//! Confirmation pop-up for actions that delete things.

use super::card;
use crate::theme;
use eframe::egui::{self, RichText};

#[derive(PartialEq)]
pub enum Answer {
    Waiting,
    Yes,
    No,
}

/// Modal with Cancel and a red confirm button. Esc or clicking outside counts as No.
pub fn confirm(ctx: &egui::Context, title: &str, message: &str, yes_label: &str) -> Answer {
    let modal = egui::Modal::new(egui::Id::unique("confirm"))
        .frame(card().inner_margin(20))
        .show(ctx, |ui| {
            ui.set_width(380.0_f32.min(ctx.content_rect().width() - 80.0));
            ui.label(RichText::new(title).size(18.0).strong().color(theme::TEXT));
            ui.add_space(4.0);
            ui.label(message);
            ui.add_space(16.0);

            let mut answer = Answer::Waiting;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let yes = egui::Button::new(RichText::new(yes_label).strong().color(theme::TEXT))
                    .fill(theme::DANGER);
                if ui.add(yes).clicked() {
                    answer = Answer::Yes;
                }
                if ui.button("Cancel").clicked() {
                    answer = Answer::No;
                }
            });
            answer
        });

    if modal.inner == Answer::Waiting && modal.should_close() {
        Answer::No
    } else {
        modal.inner
    }
}

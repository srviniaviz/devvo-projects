//! Tela de emuladores Android: lista de AVDs, iniciar/parar, criar, editar, apagar.

use crate::domain::android::{self, Action, Avd, AvdSettings};
use crate::ui::commands::hint;
use crate::ui::prelude::*;
use crate::ui::tools::AvdForm;
use crate::ui::views::docker::card;

const ON: Color32 = Color32::from_rgb(0x5f, 0xc8, 0x7a);

impl App {
    pub(crate) fn android_view(&mut self, ui: &mut Ui) {
        let state = self.tools.android.clone();
        egui::Frame::new().inner_margin(Margin { left: 22, right: 18, top: 16, bottom: 10 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 28.0), Sense::hover());
                paint_icon(ui.painter(), Icon::Android, r.center(), TEXT);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Emuladores Android").font(strong(22.0)).color(TEXT));
                    let sub = match &state {
                        Some(Ok(s)) => s.sdk.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
                        _ => String::new(),
                    };
                    ui.label(RichText::new(sub).font(mono(11.5)).color(FAINT));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, &format!("Voltar ao projeto ({})", hint(Command::Android)))
                        .clicked()
                    {
                        self.view = View::Project;
                    }
                    if icon_button(ui, Icon::Refresh, "Atualizar").clicked() {
                        self.refresh_android();
                    }
                    if let Some(Ok(s)) = &state
                        && accent_button(ui, "+ Novo emulador").clicked()
                    {
                        self.open_avd_form(None, s);
                    }
                });
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));

        let state = match state {
            None => {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| ui.add(egui::Spinner::new()));
                return;
            }
            Some(Err(e)) => {
                ui.add_space(50.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(e).color(MUTED));
                    ui.label(
                        RichText::new("Instale o Android Studio ou defina ANDROID_HOME com o caminho do SDK.")
                            .color(FAINT)
                            .small(),
                    );
                });
                return;
            }
            Some(Ok(s)) => s,
        };

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 18, right: 18, top: 12, bottom: 18 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if state.avds.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Nenhum emulador criado").color(MUTED));
                        ui.label(RichText::new("Use “+ Novo emulador” para criar um.").color(FAINT).small());
                    });
                }
                for avd in &state.avds {
                    self.avd_card(ui, avd, &state);
                    ui.add_space(10.0);
                }
            });
        });
    }

    fn avd_card(&mut self, ui: &mut Ui, avd: &Avd, state: &android::State) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 44.0), Sense::hover());
                // silhueta do aparelho (em pé ou deitado)
                let st = avd.settings();
                let size = if st.landscape || avd.device().contains("tablet") { vec2(30.0, 21.0) } else { vec2(19.0, 32.0) };
                let phone = Rect::from_center_size(r.center(), size);
                let on = avd.running();
                ui.painter().rect(
                    phone,
                    CornerRadius::same(4),
                    if on { ON.gamma_multiply(0.15) } else { RAISED },
                    Stroke::new(1.3, if on { ON } else { MUTED }),
                    StrokeKind::Middle,
                );
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(avd.name.replace('_', " ")).font(strong(15.0)).color(TEXT));
                        if let Some(serial) = &avd.serial {
                            pill(ui, &format!("ligado · {serial}"), ON, ON.gamma_multiply(0.15));
                        }
                    });
                    let tag = avd.get("tag.display");
                    let line = format!(
                        "{} · {}{} · {} · {} MB RAM · {} núcleos",
                        avd.device(),
                        avd.api(),
                        if tag.is_empty() { String::new() } else { format!(" {tag}") },
                        avd.resolution(),
                        st.ram_mb,
                        st.cores
                    );
                    ui.label(RichText::new(line).font(mono(11.5)).color(MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(!avd.running(), |ui| {
                        if icon_button(ui, Icon::Trash, "Apagar emulador").clicked() {
                            self.confirm = Some(Confirm {
                                title: format!("Apagar {}?", avd.name),
                                body: "Apaga o emulador e todos os dados dele (apps, arquivos, snapshots). Não dá para desfazer."
                                    .into(),
                                yes: "Apagar".into(),
                                op: Confirmed::Android(Action::Delete { name: avd.name.clone() }),
                            });
                        }
                        if icon_button(ui, Icon::Pencil, "Editar configuração").clicked() {
                            self.open_avd_form(Some(avd), state);
                        }
                    });
                    if icon_button(ui, Icon::Folder, "Abrir pasta do AVD").clicked() {
                        let r = process::open_explorer(&avd.dir);
                        self.sys(r);
                    }
                    ui.add_space(6.0);
                    if let Some(serial) = &avd.serial {
                        if ghost_button(ui, Icon::Stop, "Desligar", None).clicked() {
                            self.android_action(Action::Stop { serial: serial.clone() });
                        }
                    } else {
                        let more = chevron_button(ui).on_hover_text("Outras formas de iniciar");
                        egui::Popup::menu(&more).show(|ui| {
                            if ui.button("Inicialização a frio (ignora snapshot)").clicked() {
                                self.android_action(Action::Start { name: avd.name.clone(), cold: true, wipe: false });
                                ui.close();
                            }
                            if ui.button(RichText::new("Apagar dados e iniciar").color(DELETED)).clicked() {
                                self.confirm = Some(Confirm {
                                    title: format!("Apagar os dados de {}?", avd.name),
                                    body: "Volta o emulador ao estado de fábrica: apps instalados e arquivos somem."
                                        .into(),
                                    yes: "Apagar e iniciar".into(),
                                    op: Confirmed::Android(Action::Start {
                                        name: avd.name.clone(),
                                        cold: true,
                                        wipe: true,
                                    }),
                                });
                                ui.close();
                            }
                        });
                        ui.add_space(-2.0);
                        if ghost_button(ui, Icon::Play, "Iniciar", None).clicked() {
                            self.android_action(Action::Start { name: avd.name.clone(), cold: false, wipe: false });
                        }
                    }
                });
            });
        });
    }

    fn open_avd_form(&mut self, avd: Option<&Avd>, state: &android::State) {
        self.load_profiles();
        self.tools.avd_form = Some(match avd {
            Some(a) => AvdForm {
                editing: Some((a.name.clone(), a.dir.clone())),
                name: a.name.clone(),
                image: 0,
                device: a.get("hw.device.name").to_string(),
                settings: a.settings(),
            },
            None => AvdForm {
                editing: None,
                name: next_name(state),
                // prefere a imagem mais nova com Google Play
                image: state.images.iter().position(|i| i.tag == "google_apis_playstore").unwrap_or(0),
                device: "pixel_7".into(),
                settings: AvdSettings {
                    ram_mb: 2048,
                    cores: 4,
                    storage_mb: 6144,
                    keyboard: true,
                    frame: true,
                    gpu: "auto".into(),
                    landscape: false,
                },
            },
        });
    }

    pub(crate) fn avd_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.tools.avd_form.take() else { return };
        let images = match &self.tools.android {
            Some(Ok(s)) => s.images.clone(),
            _ => vec![],
        };
        let profiles = self.tools.profiles.clone();
        let mut close = false;
        let mut submit = false;
        let modal = egui::Modal::new(egui::Id::unique("avd_form")).show(ctx, |ui| {
            ui.set_width(460.0);
            let creating = form.editing.is_none();
            ui.label(
                RichText::new(if creating { "Novo emulador".to_string() } else { format!("Editar {}", form.name) })
                    .font(strong(17.0))
                    .color(TEXT),
            );
            ui.add_space(10.0);
            egui::Grid::new("avd_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                if creating {
                    ui.label(RichText::new("Nome").color(MUTED));
                    ui.add(egui::TextEdit::singleline(&mut form.name).font(mono(12.5)).desired_width(280.0));
                    ui.end_row();

                    ui.label(RichText::new("Sistema").color(MUTED));
                    if images.is_empty() {
                        ui.label(RichText::new("nenhuma system image instalada (use o SDK Manager)").color(DELETED));
                    } else {
                        form.image = form.image.min(images.len() - 1);
                        egui::ComboBox::from_id_salt("avd_image")
                            .width(280.0)
                            .selected_text(images[form.image].label())
                            .show_ui(ui, |ui| {
                                for (i, img) in images.iter().enumerate() {
                                    ui.selectable_value(&mut form.image, i, img.label());
                                }
                            });
                    }
                    ui.end_row();

                    ui.label(RichText::new("Aparelho").color(MUTED));
                    match &profiles {
                        Some(Ok(list)) => {
                            let current = list
                                .iter()
                                .find(|d| d.id == form.device)
                                .map(|d| format!("{} ({})", d.name, d.oem))
                                .unwrap_or_else(|| form.device.clone());
                            egui::ComboBox::from_id_salt("avd_device").width(280.0).selected_text(current).show_ui(
                                ui,
                                |ui| {
                                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                        for d in list.iter() {
                                            ui.selectable_value(
                                                &mut form.device,
                                                d.id.clone(),
                                                format!("{} ({})", d.name, d.oem),
                                            );
                                        }
                                    });
                                },
                            );
                        }
                        Some(Err(e)) => {
                            ui.label(RichText::new(e).color(DELETED).small());
                        }
                        None => {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(12.0));
                                ui.label(RichText::new("carregando perfis…").color(FAINT));
                            });
                        }
                    }
                    ui.end_row();
                }

                let s = &mut form.settings;
                ui.label(RichText::new("Memória RAM").color(MUTED));
                ui.add(egui::Slider::new(&mut s.ram_mb, 1024..=16384).step_by(512.0).suffix(" MB"));
                ui.end_row();
                ui.label(RichText::new("Núcleos").color(MUTED));
                let max = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(8);
                ui.add(egui::Slider::new(&mut s.cores, 1..=max));
                ui.end_row();
                ui.label(RichText::new("Armazenamento").color(MUTED));
                ui.add(egui::Slider::new(&mut s.storage_mb, 2048..=65536).step_by(1024.0).suffix(" MB"));
                ui.end_row();
                ui.label(RichText::new("Gráficos").color(MUTED));
                egui::ComboBox::from_id_salt("avd_gpu").selected_text(gpu_label(&s.gpu)).show_ui(ui, |ui| {
                    for g in ["auto", "host", "swiftshader_indirect", "off"] {
                        ui.selectable_value(&mut s.gpu, g.to_string(), gpu_label(g));
                    }
                });
                ui.end_row();
                ui.label("");
                ui.vertical(|ui| {
                    ui.checkbox(&mut s.keyboard, "Teclado do computador");
                    ui.checkbox(&mut s.frame, "Moldura do aparelho");
                    ui.checkbox(&mut s.landscape, "Começar na horizontal");
                });
                ui.end_row();
            });
            ui.add_space(14.0);
            let valid = !creating || (android::valid_name(&form.name) && !images.is_empty());
            ui.horizontal(|ui| {
                if creating && !android::valid_name(&form.name) {
                    ui.label(RichText::new("nome: só letras, números, _ . -").color(DELETED).small());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if creating { "Criar" } else { "Salvar" };
                    if ui.add_enabled(valid, egui::Button::new(RichText::new(label).color(BG)).fill(ACCENT)).clicked() {
                        submit = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        close = true;
                    }
                });
            });
        });
        if modal.should_close() {
            close = true;
        }
        if submit {
            match &form.editing {
                Some((_, dir)) => {
                    self.android_action(Action::Save { dir: dir.clone(), settings: form.settings.clone() })
                }
                None => self.android_action(Action::Create {
                    name: form.name.clone(),
                    package: images[form.image].package.clone(),
                    device: form.device.clone(),
                    settings: form.settings.clone(),
                }),
            }
            return;
        }
        if !close {
            self.tools.avd_form = Some(form);
        }
    }
}

fn gpu_label(g: &str) -> &str {
    match g {
        "auto" => "Automático",
        "host" => "Placa de vídeo (host)",
        "swiftshader_indirect" => "Software (SwiftShader)",
        "off" => "Desligado",
        other => other,
    }
}

/// "Pixel_2", "Pixel_3"… o primeiro nome livre.
fn next_name(state: &android::State) -> String {
    (1..).map(|i| format!("Pixel_{i}")).find(|n| !state.avds.iter().any(|a| &a.name == n)).unwrap()
}

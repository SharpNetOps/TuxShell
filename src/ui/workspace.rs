use super::*;

impl TuxShell {
    pub(super) fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        let p = &ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0, SIDEBAR);
        p.rect_filled(rect(r.right() - 1., r.top(), 1., r.height()), 0, BORDER);
        let full = !self.compact;
        let x = r.left();
        let y = r.top();
        let mid = if full { r.right() - 32. } else { r.center().x };
        if full {
            logo(p, self.logo.id(), pos2(x + 37., y + 39.), 34.);
            left(p, x + 63., y + 39., "TuxShell", 19., true, FOREGROUND);
            let mut job = text::LayoutJob::default();
            job.append(
                "WORKSPACE",
                0.,
                TextFormat {
                    font_id: bold_font(11.),
                    color: MUTED,
                    extra_letter_spacing: 0.8,
                    ..Default::default()
                },
            );
            let g = p.layout_job(job);
            p.galley(pos2(x + 26., y + 96. - g.size().y * 0.5), g, MUTED);
        }
        if Button::icon(
            Glyph::Panel,
            if full {
                "Collapse sidebar"
            } else {
                "Expand sidebar"
            },
        )
        .show(ui, "rail-toggle", box_at(pos2(mid, y + 39.), 36., 36.))
        .clicked()
        {
            self.compact = full;
            ui.ctx().request_repaint();
        }
        let fav = self.hosts.iter().filter(|h| h.favorite).count();
        let items = [
            (Page::Hosts, "Hosts", Glyph::Hosts, 0),
            (Page::Favorites, "Favorites", Glyph::Star, fav),
            (Page::Terminal, "Terminal", Glyph::Terminal, self.tabs.len()),
            (Page::Known, "Known hosts", Glyph::Shield, 0),
        ];
        for (i, (page, title, symbol, count)) in items.into_iter().enumerate() {
            let row = rect(
                x + 14.,
                y + if full { 115. } else { 89. } + 49. * i as f32,
                r.width() - 28.,
                43.,
            );
            let resp = hit(ui, ("nav", i), row, title);
            let selected = self.page == page;
            let col = if selected { ACCENT } else { SECONDARY };
            let t = if self.motion {
                ui.ctx().animate_bool_with_time_and_easing(
                    resp.id.with("select"),
                    selected,
                    0.16,
                    tween,
                )
            } else {
                u8::from(selected) as f32
            };
            let fill = mix(
                if resp.hovered() {
                    color(0x27282b)
                } else {
                    SIDEBAR
                },
                SELECTED,
                t,
            );
            panel(
                p,
                row,
                8,
                fill,
                if resp.has_focus() && !resp.hovered() {
                    FOCUS
                } else {
                    Color32::TRANSPARENT
                },
            );
            if t > 0. {
                p.rect_filled(
                    rect(row.left(), row.center().y - 10.5 * t, 3., 21. * t),
                    1,
                    FOCUS,
                );
            }
            glyph(
                p,
                symbol,
                pos2(row.left() + if full { 25. } else { 24. }, row.center().y),
                20.,
                col,
            );
            if full {
                left(
                    p,
                    row.left() + 49.,
                    row.center().y,
                    title,
                    14.,
                    selected,
                    col,
                );
                if count > 0 {
                    p.text(
                        row.right_center() - vec2(14., 0.),
                        Align2::RIGHT_CENTER,
                        count.to_string(),
                        FontId::proportional(12.),
                        MUTED,
                    );
                }
            }
            if resp.clicked() {
                self.goto(page);
                self.show_tab = true;
            }
            if !full {
                resp.on_hover_text(title);
            }
        }
        let rule = r.bottom() - if full { 104. } else { 75. };
        p.rect_filled(rect(x + 14., rule, r.width() - 28., 1.), 0, BORDER);
        let profile_y = r.bottom() - if full { 68. } else { 39. };
        if full {
            glyph(p, Glyph::Device, pos2(x + 36.5, profile_y), 21., SECONDARY);
            left(
                p,
                x + 56.,
                profile_y - 9.,
                "Local profile",
                13.,
                true,
                FOREGROUND,
            );
            left(
                p,
                x + 56.,
                profile_y + 10.,
                &format!("TuxShell v{RELEASE}"),
                12.,
                false,
                MUTED,
            );
            let t = if self.motion { self.phase % 8.8 } else { 0. };
            let amber = color(0xffb670);
            let credit = if t < 2.8 {
                mix(ACCENT, amber, fade(t / 2.8))
            } else if t < 5.6 {
                mix(amber, FOCUS, fade((t - 2.8) / 2.8))
            } else {
                mix(FOCUS, ACCENT, fade((t - 5.6) / 3.2))
            };
            let w = width(p, "Made by", 12., false);
            let start = r.center().x - (w + 4. + width(p, "SharpNetOps", 12., true)) * 0.5;
            left(p, start, r.bottom() - 29., "Made by", 12., false, MUTED);
            left(
                p,
                start + w + 4.,
                r.bottom() - 29.,
                "SharpNetOps",
                12.,
                true,
                credit,
            );
        }
        let motion = if self.motion {
            Button::icon(Glyph::Pause, "Pause animations")
        } else {
            Button::icon(Glyph::Play, "Enable animations")
        };
        if motion
            .show(ui, "motion", box_at(pos2(mid, profile_y), 36., 36.))
            .clicked()
        {
            match self.store.set_motion(!self.motion) {
                Ok(()) => self.motion = !self.motion,
                Err(e) => self.message(e),
            }
        }
    }

    pub(super) fn empty(
        &self,
        ui: &Ui,
        r: Rect,
        headline: &str,
        description: &str,
        button: &str,
        symbol: Glyph,
    ) -> bool {
        let p = ui.painter();
        panel(p, r, 12, SURFACE, BORDER);
        let w = ILLUSTRATION_WIDTH
            .min(r.width() - 32.)
            .min((r.height() - 185.).max(0.) * ILLUSTRATION_WIDTH / ILLUSTRATION_HEIGHT);
        let h = w * ILLUSTRATION_HEIGHT / ILLUSTRATION_WIDTH;
        let h = if h > 40. { h } else { 0. };
        let lines: Vec<&str> = description.split('\n').collect();
        let length = h
            + if h > 0. { 10. } else { 0. }
            + 31.
            + 10.
            + lines.len() as f32 * 24.
            + 22.
            + ACTION_HEIGHT;
        let x = r.center().x;
        let mut y = (r.center().y - length * 0.5).round() + 1.;
        if h > 0. {
            illustration(
                p,
                box_at(pos2(x, y + h / 2.), w, h),
                self.phase * 1000. / LIGHT_CYCLE as f32,
            );
            y += h + 10.;
        }
        center(p, pos2(x, y + 15.5), headline, 23., true, FOREGROUND);
        y += 41.;
        for line in lines {
            center(p, pos2(x, y + 8.), line, 14., false, SECONDARY);
            y += 24.;
        }
        let btn = Button::new(button, Kind::Primary).glyph(symbol);
        btn.show(
            ui,
            ("empty", button),
            box_at(
                pos2(x, y + 22. + ACTION_HEIGHT * 0.5),
                btn.width(p),
                ACTION_HEIGHT,
            ),
        )
        .clicked()
    }
    fn search(&mut self, ui: &mut Ui, r: Rect) {
        let id = Id::new("host-search");
        if self.focus_search {
            focus(ui.ctx(), id, &self.query);
            self.focus_search = false;
        }
        let focused = ui.memory(|m| m.has_focus(id));
        if focused && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.query.clear();
        }
        panel(
            ui.painter(),
            r,
            8,
            SURFACE,
            if focused { FOCUS } else { BORDER },
        );
        glyph(
            ui.painter(),
            Glyph::Search,
            r.left_center() + vec2(23., 0.),
            18.,
            SECONDARY,
        );
        let inner = Rect::from_min_max(r.min + vec2(43., 0.), r.max - vec2(80., 0.));
        let resp = edit(
            ui,
            id,
            inner,
            &mut self.query,
            "Search by name, address or username",
            false,
            true,
        );
        let mut clear = false;
        if self.query.is_empty() {
            let hint = box_at(r.right_center() - vec2(41., 0.), 58., 23.);
            panel(ui.painter(), hint, 5, Color32::TRANSPARENT, color(0x46474c));
            center(
                ui.painter(),
                hint.center(),
                "Ctrl + K",
                12.,
                false,
                SECONDARY,
            );
        } else {
            clear = Button::icon(Glyph::Close, "Clear search")
                .show(
                    ui,
                    "clear-search",
                    box_at(r.right_center() - vec2(22., 0.), 36., 36.),
                )
                .clicked();
            if clear {
                self.query.clear();
                resp.request_focus();
            }
        }
        if ui.is_enabled()
            && !clear
            && ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|at| r.contains(at) && !inner.contains(at))
            })
        {
            resp.request_focus();
        }
    }

    pub(super) fn hosts_page(&mut self, ui: &mut Ui, r: Rect) {
        let area = r.shrink2(vec2(SIDE_INSET, VERTICAL_INSET));
        let (x, y) = (area.min.x, area.min.y);
        let heading = if self.favorites { "Favorites" } else { "Hosts" };
        let p = ui.painter();
        left(p, x, y + 18., heading, 28., true, FOREGROUND);
        let count = self.tabs.iter().filter(|t| t.stage == Stage::Live).count();
        if count > 0 {
            let label = format!("{count} live session{}", if count > 1 { "s" } else { "" });
            let badge = rect(
                x + width(p, heading, 28., true) + 14.,
                y + 7.,
                width(p, &label, 12., false) + 34.,
                24.,
            );
            panel(p, badge, 12, color(0x18302f), color(0x29544d));
            let spot = badge.left_center() + vec2(13., 0.);
            p.circle_filled(spot, 3., ONLINE);
            let beat = (self.time - self.entered) / 1.1;
            if self.motion && beat < 2. {
                let t = beat.fract();
                p.circle_stroke(
                    spot,
                    3. + 4.5 * t,
                    Stroke::new(1.0_f32, ONLINE.gamma_multiply(0.9 * (1. - t))),
                );
            }
            left(
                p,
                badge.left() + 23.,
                badge.center().y,
                &label,
                12.,
                false,
                ONLINE,
            );
        }
        let subtitle = if self.favorites {
            "Your starred SSH connections".to_string()
        } else if self.hosts.is_empty() {
            "Manage your SSH connections".into()
        } else {
            format!(
                "{} saved   ·   {} starred",
                self.hosts.len(),
                self.hosts.iter().filter(|h| h.favorite).count()
            )
        };
        left(p, x, y + 50., &subtitle, 14., false, SECONDARY);
        let btn = Button::new("Add host", Kind::Primary)
            .glyph(Glyph::Plus)
            .hint("Add host (Ctrl+N)");
        let add = rect(
            area.right() - btn.width(p),
            y + 12.,
            btn.width(p),
            ACTION_HEIGHT,
        );
        if btn.show(ui, "new", add).clicked() {
            self.dialog = Some(Dialog::add());
        }
        let search = rect(x, y + 81., area.width(), SEARCH_HEIGHT);
        self.search(ui, search);
        let list = Rect::from_min_max(pos2(x, search.bottom() + 20.), area.max);
        let visible: Vec<_> = self
            .hosts
            .iter()
            .enumerate()
            .filter(|(_, h)| h.matches(&self.query, self.favorites))
            .map(|(i, _)| i)
            .collect();
        if visible.is_empty() {
            let (title, details, button, icon) = if !self.query.is_empty() {
                (
                    "No matching hosts",
                    "Try a different name, address or username.",
                    "Clear search",
                    Glyph::Hosts,
                )
            } else if self.favorites {
                (
                    "No favorites yet",
                    "Select the star on any saved host to add it here.",
                    "View hosts",
                    Glyph::Hosts,
                )
            } else {
                (
                    "Add your first host",
                    "Save a server address and username. You choose when to connect\nand verify the server key.",
                    "Add host",
                    Glyph::Plus,
                )
            };
            if self.empty(ui, list, title, details, button, icon) {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.focus_search = true;
                } else if self.favorites {
                    self.goto(Page::Hosts)
                } else {
                    self.dialog = Some(Dialog::add())
                }
            }
            return;
        }
        let mut action = None;
        let mut child = ui.new_child(UiBuilder::new().id_salt("saved-hosts").max_rect(list));
        child.set_clip_rect(list);
        child.spacing_mut().item_spacing.y = HOST_ROW_GAP;
        let overflow =
            (HOST_ROW_HEIGHT + HOST_ROW_GAP) * visible.len() as f32 - HOST_ROW_GAP > list.height();
        ScrollArea::vertical()
            .id_salt(("cards", self.favorites))
            .auto_shrink([false, false])
            .show_rows(&mut child, HOST_ROW_HEIGHT, visible.len(), |ui, range| {
                for n in range {
                    let host = &self.hosts[visible[n]];
                    let live = self
                        .tabs
                        .iter()
                        .any(|t| t.host.id == host.id && t.stage == Stage::Live);
                    let (_, r) = ui.allocate_space(vec2(
                        list.width() - if overflow { 12. } else { 0. },
                        HOST_ROW_HEIGHT,
                    ));
                    if let Some(a) = host_card(ui, r, host, live, self.motion) {
                        action = Some((a, host.clone()));
                    }
                }
            });
        if let Some((a, h)) = action {
            match a {
                CardAction::Connect => self.connect(ui.ctx(), &h.id, None),
                CardAction::Favorite => self.update_list(self.store.favorite(&h.id, !h.favorite)),
                CardAction::Menu(at) => self.menu = Some(Menu::Host(at, h)),
            }
        }
    }

    pub(super) fn known_page(&mut self, ui: &mut Ui, r: Rect) {
        let area = r.shrink2(vec2(SIDE_INSET, VERTICAL_INSET));
        let p = ui.painter();
        left(
            p,
            area.left(),
            area.top() + 18.,
            "Known hosts",
            28.,
            true,
            FOREGROUND,
        );
        let height = wrap(
            p,
            rect(area.left(), area.top() + 50., area.width(), 56.),
            "Verified server fingerprints are shared by all logins at the same address and port.",
            14.,
            SECONDARY,
            false,
        );
        let list = Rect::from_min_max(
            pos2(area.left(), area.top() + 75. + height.round()),
            area.max,
        );
        if self.pins.is_empty() {
            if self.empty(
                ui,
                list,
                "No verified servers",
                "Keys you verify on the first connection appear here.",
                "View hosts",
                Glyph::Hosts,
            ) {
                self.goto(self.home());
            }
            return;
        }
        let mut child = ui.new_child(UiBuilder::new().id_salt("pins").max_rect(list));
        child.set_clip_rect(list);
        child.spacing_mut().item_spacing.y = 10.;
        let overflow = self.pins.len() as f32 * 132. - 10. > list.height();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(&mut child, 122., self.pins.len(), |ui, range| {
                for n in range {
                    let pin = &self.pins[n];
                    let (_, r) = ui
                        .allocate_space(vec2(list.width() - if overflow { 12. } else { 0. }, 122.));
                    let p = ui.painter();
                    panel(p, r, 12, SURFACE, BORDER);
                    let top = r.min + vec2(16., 16.);
                    glyph(p, Glyph::Shield, top + vec2(11., 19.), 22., ONLINE);
                    let btn = Button::new("Forget key", Kind::Normal);
                    let b = rect(
                        r.right() - 16. - btn.width(p),
                        top.y,
                        btn.width(p),
                        ACTION_HEIGHT,
                    );
                    ellipsis(
                        p,
                        rect(top.x + 32., top.y, b.left() - top.x - 42., 38.),
                        &pin.endpoint(),
                        16.,
                        true,
                        FOREGROUND,
                        true,
                    );
                    if btn.show(ui, ("forget-key", n), b).clicked() {
                        self.dialog = Some(Dialog::Confirm(Confirm::ForgetKey(pin.clone())));
                    }
                    left(
                        p,
                        top.x,
                        top.y + 82.,
                        &format!(
                            "{}   ·   Verified {}",
                            pin.key.algorithm,
                            local_date(&pin.verified)
                        ),
                        13.,
                        false,
                        SECONDARY,
                    );
                    selectable(
                        ui,
                        rect(top.x, top.y + 46., r.width() - 32., 24.),
                        &pin.key.display(),
                        ACCENT,
                        FontId::proportional(14.),
                    );
                }
            });
    }
}
enum CardAction {
    Favorite,
    Connect,
    Menu(Pos2),
}
fn host_card(ui: &Ui, r: Rect, h: &Host, live: bool, motion: bool) -> Option<CardAction> {
    let p = ui.painter();
    let hover = ui.rect_contains_pointer(r) && ui.is_enabled();
    let active = if motion {
        ui.ctx().animate_bool_with_time_and_easing(
            ui.make_persistent_id(("card", &h.id)),
            hover,
            0.16,
            tween,
        )
    } else {
        u8::from(hover) as f32
    };
    panel(
        p,
        r,
        12,
        mix(SURFACE, color(0x292323), active),
        mix(BORDER, color(0x925044), active),
    );
    let cy = r.center().y;
    let bar = if live {
        25. + 19. * active
    } else {
        44. * active
    };
    if bar > 0. {
        p.rect_filled(
            rect(r.left(), cy - bar / 2., 3., bar),
            2,
            if live { ONLINE } else { FOCUS },
        );
    }
    let c = pos2(r.left() + 39.5, cy);
    let sz = 43. * (1. + 0.05 * active);
    p.rect_filled(
        box_at(c, sz, sz),
        10,
        if live { color(0x1c3938) } else { SELECTED },
    );
    glyph(
        p,
        Glyph::Hosts,
        c,
        24. * (1. + 0.05 * active),
        if live { ONLINE } else { ACCENT },
    );
    let more = box_at(pos2(r.right() - 30., cy), 36., 36.);
    let connect_btn = Button::new("Connect", Kind::Normal);
    let w = connect_btn.width(p);
    let connect = rect(more.left() - 13. - w, cy - 19., w, ACTION_HEIGHT);
    let star = box_at(pos2(connect.left() - 31., cy), 36., 36.);
    let mut end = star.left() - 13.;
    if r.width() >= AUTHENTICATION_DETAILS_THRESHOLD {
        let start = end - 132.;
        left(
            p,
            start,
            cy - 9.,
            if h.key_path.is_some() {
                "Private key"
            } else {
                "Password"
            },
            13.,
            false,
            color(0xd1cdca),
        );
        let last = if live {
            "Connected".into()
        } else {
            h.last
                .as_deref()
                .map(local_date)
                .filter(|s| !s.is_empty())
                .unwrap_or("Never connected".into())
        };
        ellipsis(
            p,
            rect(start, cy + 1., 132., 20.),
            &last,
            12.,
            false,
            if live { ONLINE } else { MUTED },
            false,
        );
        end = start - 13.;
    }
    let start = r.left() + 74.;
    ellipsis(
        p,
        rect(start, cy - 22., end - start, 24.),
        &h.name,
        16.,
        true,
        FOREGROUND,
        false,
    );
    ellipsis(
        p,
        rect(start, cy + 2., end - start, 21.),
        &h.login(),
        13.,
        false,
        SECONDARY,
        true,
    );
    let favorite = if h.favorite {
        Button::icon(Glyph::FilledStar, "Remove from favorites").tint(STAR)
    } else {
        Button::icon(Glyph::Star, "Add to favorites")
    };
    let clicked_star = favorite.show(ui, ("star", &h.id), star).clicked();
    let clicked_connect = connect_btn.show(ui, ("connect", &h.id), connect).clicked();
    let clicked_more = Button::icon(Glyph::More, "Host actions")
        .show(ui, ("more", &h.id), more)
        .clicked();
    if hover && ui.input(|i| i.pointer.secondary_clicked()) {
        return Some(CardAction::Menu(
            ui.input(|i| i.pointer.interact_pos())
                .unwrap_or(more.left_bottom()),
        ));
    }
    if clicked_star {
        Some(CardAction::Favorite)
    } else if clicked_connect {
        Some(CardAction::Connect)
    } else if clicked_more {
        Some(CardAction::Menu(more.left_bottom()))
    } else {
        None
    }
}

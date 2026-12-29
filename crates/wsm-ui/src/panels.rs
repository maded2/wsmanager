use crate::icons::multi_svg_icon;
use crate::theme;
use crate::{Message, WsDaemon};
use iced::widget::{
    button, column, container, horizontal_rule, image, row, scrollable, text, text_input, Space,
};
use iced::{Alignment, Element, Length};
use wsm_core::{
    format_permissions, format_size, ContentPreview, InspectorTab, JobStatus, ProcessesTab,
};
use wsm_platform::FinderFilter;

impl WsDaemon {
    pub(crate) fn view_inspector(&self) -> Element<'_, Message> {
        let tabs = row![
            tab_btn(
                "1 Attributes",
                self.inspector.tab == InspectorTab::Attributes,
                Message::OpenInspector(InspectorTab::Attributes),
            ),
            tab_btn(
                "2 Contents",
                self.inspector.tab == InspectorTab::Contents,
                Message::OpenInspector(InspectorTab::Contents),
            ),
            tab_btn(
                "3 Tools",
                self.inspector.tab == InspectorTab::Tools,
                Message::OpenInspector(InspectorTab::Tools),
            ),
            tab_btn(
                "4 Access",
                self.inspector.tab == InspectorTab::AccessControl,
                Message::OpenInspector(InspectorTab::AccessControl),
            ),
        ]
        .spacing(4);

        let p = self.palette();
        let viewer_sel = self
            .focused_viewer
            .and_then(|id| self.viewers.get(&id));
        let selected_count = viewer_sel.map(|v| v.selected_nodes.len()).unwrap_or(0);
        let selected_node = viewer_sel.and_then(|v| v.selected_node.as_ref());

        let header = if selected_count > 1 {
            column![
                row![
                    multi_svg_icon(24.0, p.ink),
                    text(format!("{selected_count} items selected")).size(15),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(
                    viewer_sel
                        .map(|v| v.current_path.display().to_string())
                        .unwrap_or_default()
                )
                .size(11)
                .color(p.ink_muted),
            ]
            .spacing(4)
        } else if let Some(node) = selected_node {
            column![
                row![
                    self.icons.node_icon(node, 24.0, p.ink),
                    text(node.name.clone()).size(15),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(node.path.display().to_string())
                    .size(11)
                    .color(p.ink_muted),
            ]
            .spacing(4)
        } else {
            column![text("No item selected").size(14).color(p.ink_muted)]
        };

        let body: Element<'_, Message> = match (selected_node, self.inspector.tab) {
            (None, _) => container(
                text("Select a file or folder in a File Viewer to inspect.")
                    .size(13)
                    .color(self.palette().ink_muted),
            )
            .padding(16)
            .into(),
            (Some(node), InspectorTab::Attributes) => {
                let modified = node
                    .modified
                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "Unknown".into());

                let perm_bit = |label: &'static str, mask: u32| {
                    let on = (self.inspector.edited_mode & mask) != 0;
                    button(text(if on { label } else { "−" }).size(12))
                        .width(Length::Fixed(34.0))
                        .padding([4, 6])
                        .style(if on {
                            theme::active_tab_button
                        } else {
                            theme::next_button
                        })
                        .on_press(Message::InspectorTogglePerm(mask))
                };

                let matrix = column![
                    row![
                        text("Owner:").size(12).width(Length::Fixed(64.0)),
                        perm_bit("R", 0o400),
                        perm_bit("W", 0o200),
                        perm_bit("X", 0o100),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    row![
                        text("Group:").size(12).width(Length::Fixed(64.0)),
                        perm_bit("R", 0o040),
                        perm_bit("W", 0o020),
                        perm_bit("X", 0o010),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    row![
                        text("Other:").size(12).width(Length::Fixed(64.0)),
                        perm_bit("R", 0o004),
                        perm_bit("W", 0o002),
                        perm_bit("X", 0o001),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                ]
                .spacing(6);

                let mode_str = format!(
                    "{} (0o{:03o})",
                    format_permissions(self.inspector.edited_mode),
                    self.inspector.edited_mode & 0o777
                );

                column![
                    text(format!("Kind: {}", node.kind.label())).size(13),
                    text(format!("Size: {}", format_size(node.size))).size(13),
                    text(format!("Modified: {modified}")).size(13),
                    horizontal_rule(1),
                    text(format!("Permissions: {mode_str}")).size(13),
                    matrix,
                    button(text("Apply Permissions (chmod)").size(12))
                        .padding([5, 12])
                        .style(theme::next_button)
                        .on_press(Message::InspectorApplyPerms),
                ]
                .spacing(8)
                .into()
            }
            (Some(_), InspectorTab::Contents) => match &self.inspector.preview {
                ContentPreview::Text(content) => container(
                    scrollable(text(content.clone()).size(12)).height(Length::Fill),
                )
                .padding(8)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::column_panel)
                .into(),
                ContentPreview::Image(path) => container(
                    image(image::Handle::from_path(path))
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .padding(8)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::column_panel)
                .into(),
                ContentPreview::DirectorySummary {
                    item_count,
                    total_bytes,
                } => column![
                    text("Directory Summary").size(14),
                    text(format!("Immediate items: {item_count}")).size(13),
                    text(format!("Shallow size: {}", format_size(*total_bytes))).size(13),
                ]
                .spacing(6)
                .into(),
                ContentPreview::Binary { size } => column![
                    text("Binary / Non-UTF-8 File").size(14),
                    text(format!("Size: {}", format_size(*size))).size(13),
                ]
                .spacing(6)
                .into(),
                ContentPreview::None => text("No preview available.").size(13).into(),
            },
            (Some(node), InspectorTab::Tools) => {
                let ext = node
                    .path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                let current_default = self
                    .config
                    .extension_handlers
                    .defaults
                    .get(&ext)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "System Default".into());

                let mut app_list = column![].spacing(4);
                for app in &self.installed_apps {
                    let line = row![
                        text(app.name.clone()).size(12).width(Length::Fill),
                        button(text("Open").size(11))
                            .padding([3, 8])
                            .style(theme::next_button)
                            .on_press(Message::InspectorOpenWith {
                                file: node.path.clone(),
                                app: app.path.clone(),
                            }),
                        button(text("Default").size(11))
                            .padding([3, 8])
                            .style(theme::next_button)
                            .on_press(Message::InspectorSetDefault {
                                ext: ext.clone(),
                                app: app.path.clone(),
                            }),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center);
                    app_list = app_list.push(line);
                }

                column![
                    text(format!(
                        "Extension: {}",
                        if ext.is_empty() { "(none)" } else { &ext }
                    ))
                    .size(13),
                    text(format!("Default Handler: {current_default}"))
                        .size(12)
                        .color(self.palette().ink_muted),
                    horizontal_rule(1),
                    scrollable(app_list).height(Length::Fill),
                ]
                .spacing(6)
                .into()
            }
            (Some(node), InspectorTab::AccessControl) => {
                let mut col = column![
                    text("Extended Attributes & POSIX ACLs").size(13),
                    container(
                        scrollable(text(self.inspector.acl_summary.clone()).size(12))
                            .height(Length::Fill),
                    )
                    .padding(8)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(theme::column_panel),
                ]
                .spacing(6);

                if let Some(target) = &node.symlink_target {
                    col = col.push(text(format!("Symlink Target: {}", target.display())).size(12));
                }
                col.into()
            }
        };

        let status = text(self.inspector.status.as_deref().unwrap_or("Inspector ready"))
            .size(11)
            .color(self.palette().ink_muted);

        container(
            column![
                tabs,
                horizontal_rule(1),
                header,
                horizontal_rule(1),
                container(body).height(Length::Fill).width(Length::Fill),
                horizontal_rule(1),
                status,
            ]
            .spacing(8)
            .padding(10),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::window_surface)
        .into()
    }

    pub(crate) fn view_processes(&self) -> Element<'_, Message> {
        let tabs = row![
            tab_btn(
                "Applications",
                self.processes_tab == ProcessesTab::Applications,
                Message::SwitchProcessesTab(ProcessesTab::Applications),
            ),
            tab_btn(
                "Background",
                self.processes_tab == ProcessesTab::Background,
                Message::SwitchProcessesTab(ProcessesTab::Background),
            ),
            Space::with_width(Length::Fill),
            button(text("Refresh").size(12))
                .padding([4, 10])
                .style(theme::next_button)
                .on_press(Message::RefreshProcesses),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let body: Element<'_, Message> = match self.processes_tab {
            ProcessesTab::Applications => {
                let mut rows = column![].spacing(4);
                for proc in &self.processes {
                    let line = row![
                        text(format!("{}", proc.pid))
                            .size(12)
                            .width(Length::Fixed(64.0)),
                        text(proc.name.clone()).size(12).width(Length::Fill),
                        text(format!("{} MB", proc.memory_kb / 1024))
                            .size(12)
                            .width(Length::Fixed(72.0)),
                        button(text("Quit").size(11))
                            .padding([2, 8])
                            .style(theme::next_button)
                            .on_press(Message::KillProcess {
                                pid: proc.pid,
                                force: false,
                            }),
                        button(text("Kill").size(11))
                            .padding([2, 8])
                            .style(theme::next_button)
                            .on_press(Message::KillProcess {
                                pid: proc.pid,
                                force: true,
                            }),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center);
                    rows = rows.push(
                        container(line)
                            .padding([4, 8])
                            .width(Length::Fill)
                            .style(theme::column_panel),
                    );
                }
                scrollable(rows).height(Length::Fill).into()
            }
            ProcessesTab::Background => {
                let mut rows = column![].spacing(4);
                if self.background_jobs.is_empty() {
                    rows = rows.push(
                        text("No background workspace operations recorded yet.")
                            .size(12)
                            .color(self.palette().ink_muted),
                    );
                } else {
                    for job in self.background_jobs.iter().rev() {
                        let badge = match &job.status {
                            JobStatus::Running => "RUNNING".to_string(),
                            JobStatus::Completed => "DONE".to_string(),
                            JobStatus::Failed(e) => format!("FAILED: {e}"),
                        };
                        let line = row![
                            text(format!("#{}", job.id))
                                .size(12)
                                .width(Length::Fixed(40.0)),
                            text(job.description.clone()).size(12).width(Length::Fill),
                            text(badge).size(11).color(self.palette().ink_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center);
                        rows = rows.push(
                            container(line)
                                .padding([5, 8])
                                .width(Length::Fill)
                                .style(theme::column_panel),
                        );
                    }
                }
                scrollable(rows).height(Length::Fill).into()
            }
        };

        container(
            column![tabs, horizontal_rule(1), body]
                .spacing(8)
                .padding(10),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::window_surface)
        .into()
    }

    pub(crate) fn view_finder(&self) -> Element<'_, Message> {
        let filter_btn = |label: &'static str, f: FinderFilter| {
            let active = self.finder_filter == f;
            button(text(label).size(11))
                .padding([3, 8])
                .style(if active {
                    theme::active_tab_button
                } else {
                    theme::next_button
                })
                .on_press(Message::FinderFilterChanged(f))
        };

        let controls = column![
            text("Workspace Finder").size(15),
            text(format!("Root: {}", self.finder_root.display()))
                .size(11)
                .color(self.palette().ink_muted),
            text_input("Filename contains...", &self.finder_name)
                .on_input(Message::FinderNameChanged)
                .padding(6),
            text_input("File content contains...", &self.finder_content)
                .on_input(Message::FinderContentChanged)
                .padding(6),
            row![
                filter_btn("All", FinderFilter::All),
                filter_btn("Folders", FinderFilter::FoldersOnly),
                filter_btn("Files", FinderFilter::FilesOnly),
                Space::with_width(Length::Fill),
                button(text("Search").size(12))
                    .padding([4, 12])
                    .style(theme::active_tab_button)
                    .on_press(Message::RunFinder),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6);

        let mut results = column![].spacing(3);
        for hit in &self.finder_hits {
            let badge = if hit.is_dir { "[DIR]" } else { "[DOC]" };
            let line = row![
                text(badge).size(11).color(self.palette().ink_muted),
                text(hit.name.clone()).size(12),
                Space::with_width(Length::Fill),
                text(hit.path.display().to_string())
                    .size(11)
                    .color(self.palette().ink_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            results = results.push(
                button(line)
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(theme::next_button)
                    .on_press(Message::FinderOpenHit(hit.path.clone())),
            );
        }

        container(
            column![
                controls,
                horizontal_rule(1),
                text(format!("{} results", self.finder_hits.len()))
                    .size(11)
                    .color(self.palette().ink_muted),
                scrollable(results).height(Length::Fill),
            ]
            .spacing(6)
            .padding(10),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::window_surface)
        .into()
    }
}

fn tab_btn(label: &'static str, active: bool, msg: Message) -> Element<'static, Message> {
    button(text(label).size(12))
        .padding([4, 10])
        .style(if active {
            theme::active_tab_button
        } else {
            theme::next_button
        })
        .on_press(msg)
        .into()
}

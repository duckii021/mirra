"""Reaction dashboard and expression browser, owned by the mode."""

import customtkinter as ctk
from PIL import Image, ImageDraw
from mirra.modes.base import ModeController
from mirra.ui.views import ModeView
from .assets import find_asset_file
from .catalog import POSE_CATALOG, PoseInfo
from .settings import MODE_ID
from .guide import build_reaction_guide
from mirra.ui.theme import (
    ACCENT_AMBER,
    ACCENT_AMBER_HOVER,
    ACCENT_INDIGO,
    ACCENT_INDIGO_HOVER,
    ACCENT_RED,
    ACCENT_RED_HOVER,
    ACCENT_SKY,
    ACCENT_SKY_HOVER,
    BADGE_LIVE_FG,
    BG_CARD,
    BG_CARD_ALT,
    BG_INPUT,
    BORDER,
    BORDER_ACCENT,
    BTN_MUTED,
    BTN_MUTED_HOVER,
    FONT_FAMILY,
    MONO_FAMILY,
    TEXT_MUTED,
    TEXT_PRIMARY,
    TEXT_SECONDARY,
)


def _make_missing_thumb(label: str, size: int = 72) -> Image.Image:
    img = Image.new("RGBA", (size, size), (24, 32, 54, 255))
    draw = ImageDraw.Draw(img)
    draw.rounded_rectangle(
        [4, 4, size - 5, size - 5], radius=12, fill=(127, 29, 29, 255), outline=(248, 113, 113, 255), width=2
    )
    draw.text((12, size // 2 - 7), label[:8], fill=(254, 226, 226, 255))
    return img


def _load_pose_thumbnail(pose_id: str, size: int = 72) -> ctk.CTkImage:
    path = find_asset_file(pose_id)
    canvas = Image.new("RGBA", (size, size), (14, 20, 34, 255))
    if path:
        try:
            with Image.open(path) as im:
                frame = im.convert("RGBA")
                frame.thumbnail((size - 6, size - 6), Image.Resampling.LANCZOS)
                x = (size - frame.width) // 2
                y = (size - frame.height) // 2
                canvas.paste(frame, (x, y), frame)
                return ctk.CTkImage(light_image=canvas, dark_image=canvas, size=(size, size))
        except Exception:
            pass
    fallback = _make_missing_thumb(pose_id, size=size)
    return ctk.CTkImage(light_image=fallback, dark_image=fallback, size=(size, size))


class ReactionView(ModeView):
    log_height = 120

    def __init__(self, parent, controller: ModeController):
        super().__init__(parent, fg_color="transparent")
        self.controller = controller
        self.running = False
        self.worker_action = None
        self.active_reaction_tab = "Bảng điều khiển"
        self.pose_test_buttons = []
        self.pose_thumbnails = {}
        self._pose_cards = {}
        self._pose_thumbnail_labels = {}
        self._visible_pose_ids = ()
        self._empty_pose_label = None
        self._active_tab_frame = None
        self.active_filter = "Tất cả"
        self.search_var = ctk.StringVar(value="")
        self._build_reaction_view(self)

    def set_running(self, running, action):
        self.running, self.worker_action = running, action
        for button in (self.btn_calibrate, self.btn_preview, self.btn_vcam):
            button.configure(state="disabled" if running else "normal")
        is_stream = running and action in ("preview", "vcam")
        for button in (self.hud_btn, self.recalib_live_btn):
            button.configure(state="normal" if is_stream else "disabled")
        self.stop_btn.configure(state="normal" if running else "disabled")
        for button in self.pose_test_buttons:
            button.configure(state="normal" if is_stream else "disabled", fg_color=ACCENT_INDIGO if is_stream else BTN_MUTED)

    def set_status(self, text, color):
        self.status_label.configure(text=text)
        self.status_dot.configure(text_color=color)

    def _build_reaction_view(self, parent: ctk.CTkFrame):
        parent.grid_columnconfigure(0, weight=1)
        parent.grid_rowconfigure(1, weight=1)

        self.reaction_seg = ctk.CTkSegmentedButton(
            parent,
            values=["Bảng điều khiển", "14 Biểu cảm"],
            height=34,
            corner_radius=10,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=BG_CARD,
            selected_color=ACCENT_INDIGO,
            selected_hover_color=ACCENT_INDIGO_HOVER,
            unselected_color=BG_CARD,
            unselected_hover_color=BG_CARD_ALT,
            text_color=TEXT_PRIMARY,
            command=self._switch_reaction_tab,
        )
        self.reaction_seg.set("Bảng điều khiển")
        self.reaction_seg.grid(row=0, column=0, sticky="ew", pady=(0, 10))

        self.reaction_stack = ctk.CTkFrame(parent, fg_color="transparent")
        self.reaction_stack.grid(row=1, column=0, sticky="nsew")
        self.reaction_stack.grid_columnconfigure(0, weight=1)
        self.reaction_stack.grid_rowconfigure(0, weight=1)

        self.reaction_dash_frame = ctk.CTkFrame(self.reaction_stack, fg_color="transparent")
        self.reaction_poses_frame = ctk.CTkFrame(self.reaction_stack, fg_color="transparent")

        self._build_reaction_dashboard(self.reaction_dash_frame)
        # Prepare the active mode's small browser once while its window is hidden.
        # Keeping this page unmapped avoids resize work without penalizing first visit.
        self._build_poses_view(self.reaction_poses_frame)
        self._switch_reaction_tab("Bảng điều khiển")

    def _switch_reaction_tab(self, tab_name: str):
        if tab_name == "14 Biểu cảm":
            target = self.reaction_poses_frame
        else:
            target = self.reaction_dash_frame
        if target is self._active_tab_frame:
            return
        if self._active_tab_frame is not None:
            self._active_tab_frame.grid_remove()
        target.grid(row=0, column=0, sticky="nsew")
        self._active_tab_frame = target
        self.active_reaction_tab = tab_name
        self.reaction_seg.set(tab_name)
        self.controller.sync_layout()

    def _build_reaction_dashboard(self, df: ctk.CTkFrame):
        df.grid_columnconfigure(0, weight=1)

        # Row 0: Live runtime status banner
        self.status_banner = ctk.CTkFrame(df, fg_color=BG_CARD, corner_radius=12, border_width=1, border_color=BORDER)
        self.status_banner.grid(row=0, column=0, sticky="ew", pady=(0, 10))
        self.status_banner.grid_columnconfigure(1, weight=1)

        self.status_dot = ctk.CTkLabel(
            self.status_banner, text="●", font=(FONT_FAMILY, 16, "bold"), text_color="#10B981"
        )
        self.status_dot.grid(row=0, column=0, padx=(14, 8), pady=10)

        self.status_label = ctk.CTkLabel(
            self.status_banner,
            text="Sẵn sàng",
            font=(FONT_FAMILY, 13, "bold"),
            text_color=TEXT_PRIMARY,
            anchor="w",
        )
        self.status_label.grid(row=0, column=1, sticky="w", pady=10)

        live_controls = ctk.CTkFrame(self.status_banner, fg_color="transparent")
        live_controls.grid(row=0, column=2, sticky="e", padx=12, pady=8)

        self.hud_btn = ctk.CTkButton(
            live_controls,
            text="Bật/Tắt HUD (d)",
            width=116,
            height=30,
            corner_radius=8,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=BTN_MUTED,
            hover_color=BTN_MUTED_HOVER,
            command=lambda: self.controller.send_worker_command("hud"),
        )
        self.recalib_live_btn = ctk.CTkButton(
            live_controls,
            text="Đo lại mặt (c)",
            width=112,
            height=30,
            corner_radius=8,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=BTN_MUTED,
            hover_color=BTN_MUTED_HOVER,
            command=lambda: self.controller.send_worker_command("recalibrate"),
        )
        self.stop_btn = ctk.CTkButton(
            live_controls,
            text="⏹ Dừng",
            width=96,
            height=30,
            corner_radius=8,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=ACCENT_RED,
            hover_color=ACCENT_RED_HOVER,
            command=self.controller.stop_worker,
        )
        self.hud_btn.pack(side="left", padx=(0, 6))
        self.recalib_live_btn.pack(side="left", padx=(0, 6))
        self.stop_btn.pack(side="left")

        # Row 1: 3 Primary Action Cards
        df.grid_rowconfigure(1, weight=1)
        self.dashboard_scroll = build_reaction_guide(df, self.controller)
        self.dashboard_scroll.grid(row=1, column=0, sticky="nsew")
        self.dashboard_scroll.grid_columnconfigure(0, weight=1)
        cards_row = ctk.CTkFrame(self.dashboard_scroll.document, fg_color="transparent")
        for col in range(3):
            cards_row.grid_columnconfigure(col, weight=1, uniform="action_cards")

        self.btn_calibrate = self._build_action_card(
            parent=cards_row,
            col=0,
            tag="BƯỚC 1 · KHUÔN MẶT",
            title="Hiệu chỉnh khuôn mặt",
            desc="Nhìn thẳng webcam 7 giây với nét mặt bình thường để Reaction học ngưỡng biểu cảm riêng của bạn và lưu lại.",
            button_text="Hiệu chỉnh ngay (7s)",
            fg=ACCENT_AMBER,
            hover=ACCENT_AMBER_HOVER,
            text_fg="#0B0F19",
            border=BORDER,
            command=lambda: self.controller.start_mode(MODE_ID, "calibrate"),
        )
        self.btn_preview = self._build_action_card(
            parent=cards_row,
            col=1,
            tag="BƯỚC 2 · THỬ NGHIỆM",
            title="Preview (Xem trước)",
            desc="Mở cửa sổ xem trước nhận diện biểu cảm và meme ngay trên máy (chưa phát ra Camera Ảo cho Zoom/Meet).",
            button_text="Chạy Preview",
            fg=ACCENT_SKY,
            hover=ACCENT_SKY_HOVER,
            text_fg="#FFFFFF",
            border=BORDER,
            command=lambda: self.controller.start_mode(MODE_ID, "preview"),
        )
        self.btn_vcam = self._build_action_card(
            parent=cards_row,
            col=2,
            tag="BƯỚC 3 · DÙNG TRONG CUỘC HỌP",
            title="Bật Camera Ảo (Chạy thật)",
            desc="Phát luồng video đã ghép meme ra Camera Ảo để chọn trong Zoom, Google Meet, Microsoft Teams hoặc Discord.",
            button_text="Bật Camera Ảo",
            fg=ACCENT_INDIGO,
            hover=ACCENT_INDIGO_HOVER,
            text_fg="#FFFFFF",
            border=BORDER_ACCENT,
            command=lambda: self.controller.start_mode(MODE_ID, "vcam"),
        )

        self.reaction_guide = self.dashboard_scroll
        self.reaction_guide.set_actions(cards_row)

    def _build_action_card(
        self,
        parent,
        col: int,
        tag: str,
        title: str,
        desc: str,
        button_text: str,
        fg: str,
        hover: str,
        text_fg: str,
        border: str,
        command,
    ) -> ctk.CTkButton:
        padx = (0, 6) if col == 0 else ((6, 6) if col == 1 else (6, 0))
        card = ctk.CTkFrame(parent, fg_color=BG_CARD, corner_radius=14, border_width=1, border_color=border)
        card.grid(row=0, column=col, sticky="nsew", padx=padx)
        card.grid_columnconfigure(0, weight=1)
        card.grid_rowconfigure(2, weight=1)

        ctk.CTkLabel(card, text=tag, font=(FONT_FAMILY, 11, "bold"), text_color=fg, anchor="w", wraplength=195, justify="left").grid(
            row=0, column=0, sticky="w", padx=14, pady=(12, 4)
        )
        ctk.CTkLabel(card, text=title, font=(FONT_FAMILY, 15, "bold"), text_color=TEXT_PRIMARY, anchor="w", wraplength=195, justify="left").grid(
            row=1, column=0, sticky="w", padx=14, pady=(0, 6)
        )
        ctk.CTkLabel(
            card,
            text=desc,
            font=(FONT_FAMILY, 12),
            text_color=TEXT_SECONDARY,
            justify="left",
            wraplength=195,
            anchor="nw",
        ).grid(row=2, column=0, sticky="nsew", padx=14, pady=(0, 12))

        btn = ctk.CTkButton(
            card,
            text=button_text,
            height=38,
            corner_radius=10,
            font=(FONT_FAMILY, 13, "bold"),
            fg_color=fg,
            hover_color=hover,
            text_color=text_fg,
            command=command,
        )
        btn.grid(row=3, column=0, sticky="ew", padx=14, pady=(0, 14))
        return btn

    def _build_poses_view(self, pf: ctk.CTkFrame):
        pf.grid_columnconfigure(0, weight=1)
        pf.grid_rowconfigure(1, weight=1)

        toolbar = ctk.CTkFrame(pf, fg_color=BG_CARD, corner_radius=12, border_width=1, border_color=BORDER)
        toolbar.grid(row=0, column=0, sticky="ew", pady=(0, 10))

        self.filter_seg = ctk.CTkSegmentedButton(
            toolbar,
            values=["Tất cả", "2 tay", "1 tay", "Biểu cảm mặt", "Khác"],
            height=32,
            corner_radius=8,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=BG_INPUT,
            selected_color=ACCENT_INDIGO,
            selected_hover_color=ACCENT_INDIGO_HOVER,
            unselected_color=BG_INPUT,
            unselected_hover_color=BG_CARD_ALT,
            command=self._on_filter_change,
        )
        self.filter_seg.set("Tất cả")
        self.filter_seg.pack(side="left", padx=12, pady=10)

        self.search_entry = ctk.CTkEntry(
            toolbar,
            textvariable=self.search_var,
            placeholder_text="Tìm biểu cảm...",
            width=160,
            height=32,
            corner_radius=8,
            fg_color=BG_INPUT,
            border_color=BORDER,
            font=(FONT_FAMILY, 12),
        )
        self.search_entry.pack(side="left", padx=(4, 8), pady=10)
        self.search_var.trace_add("write", lambda *_: self._render_pose_cards())

        right = ctk.CTkFrame(toolbar, fg_color="transparent")
        right.pack(side="right", padx=12, pady=10)
        ctk.CTkButton(
            right,
            text="Làm mới ảnh",
            width=102,
            height=32,
            corner_radius=8,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=BTN_MUTED,
            hover_color=BTN_MUTED_HOVER,
            command=self._reload_pose_thumbnails,
        ).pack(side="left", padx=(0, 8))
        ctk.CTkButton(
            right,
            text="Mở assets/reaction/",
            width=142,
            height=32,
            corner_radius=8,
            font=(FONT_FAMILY, 12, "bold"),
            fg_color=ACCENT_INDIGO,
            hover_color=ACCENT_INDIGO_HOVER,
            command=lambda: self.controller.open_mode_assets(MODE_ID),
        ).pack(side="left")

        self.poses_scroll = ctk.CTkScrollableFrame(
            pf, fg_color=BG_INPUT, corner_radius=12, border_width=1, border_color=BORDER
        )
        self.poses_scroll._parent_canvas.configure(yscrollincrement=2)
        self.poses_scroll.grid(row=1, column=0, sticky="nsew")
        self.poses_scroll.grid_columnconfigure(0, weight=1, uniform="pose_cols")
        self.poses_scroll.grid_columnconfigure(1, weight=1, uniform="pose_cols")

        self._reload_pose_thumbnails()

    def _on_filter_change(self, val: str):
        self.active_filter = val
        self._render_pose_cards()

    def _reload_pose_thumbnails(self):
        self.pose_thumbnails = {pose.id: _load_pose_thumbnail(pose.id, size=72) for pose in POSE_CATALOG}
        for pose_id, label in self._pose_thumbnail_labels.items():
            label.configure(image=self.pose_thumbnails[pose_id])
        self._render_pose_cards()

    def _matches_pose_filter(self, pose: PoseInfo) -> bool:
        query = self.search_var.get().strip().lower()
        if query and query not in pose.title.lower() and query not in pose.id.lower() and query not in pose.how_to.lower():
            return False
        if self.active_filter == "Tất cả":
            return True
        if self.active_filter == "Khác":
            return pose.category not in ("2 tay", "1 tay", "Biểu cảm mặt")
        return pose.category == self.active_filter

    def _render_pose_cards(self):
        filtered = [p for p in POSE_CATALOG if self._matches_pose_filter(p)]
        pose_ids = tuple(pose.id for pose in filtered)
        if pose_ids == self._visible_pose_ids and (pose_ids or self._empty_pose_label is not None):
            return
        previous = {pose_id: index for index, pose_id in enumerate(self._visible_pose_ids)}
        for pose_id in previous.keys() - set(pose_ids):
            self._pose_cards[pose_id].grid_remove()

        if not filtered:
            if self._empty_pose_label is None:
                self._empty_pose_label = ctk.CTkLabel(
                    self.poses_scroll,
                    text="Không tìm thấy biểu cảm nào phù hợp.",
                    font=(FONT_FAMILY, 13),
                    text_color=TEXT_MUTED,
                )
            self._empty_pose_label.grid(row=0, column=0, columnspan=2, pady=40)
        elif self._empty_pose_label is not None:
            self._empty_pose_label.grid_remove()

        is_live = self.running and self.worker_action in ("preview", "vcam")
        for idx, pose in enumerate(filtered):
            if pose.id not in self._pose_cards:
                self._pose_cards[pose.id] = self._build_pose_card(pose, is_live)
            if previous.get(pose.id) != idx:
                row, col = divmod(idx, 2)
                self._pose_cards[pose.id].grid(row=row, column=col, sticky="nsew", padx=6, pady=6)
        self._visible_pose_ids = pose_ids

    def _build_pose_card(self, pose: PoseInfo, is_live: bool):
        card = ctk.CTkFrame(self.poses_scroll, fg_color=BG_CARD, corner_radius=12, border_width=1, border_color=BORDER)
        card.grid_columnconfigure(1, weight=1)

        thumb = self.pose_thumbnails.get(pose.id)
        thumbnail_label = ctk.CTkLabel(
            card,
            text="",
            image=thumb,
            width=72,
            height=72,
            fg_color=BG_INPUT,
            corner_radius=10,
        )
        thumbnail_label.grid(row=0, column=0, rowspan=2, padx=10, pady=10, sticky="nw")
        self._pose_thumbnail_labels[pose.id] = thumbnail_label

        top = ctk.CTkFrame(card, fg_color="transparent")
        top.grid(row=0, column=1, sticky="ew", padx=(0, 10), pady=(10, 4))
        ctk.CTkLabel(top, text=pose.title, font=(FONT_FAMILY, 13, "bold"), text_color=TEXT_PRIMARY).pack(side="left")

        ctk.CTkLabel(
            top,
            text=f" Phím {pose.key} ",
            font=(MONO_FAMILY, 11, "bold"),
            fg_color=BTN_MUTED,
            text_color=BADGE_LIVE_FG,
            corner_radius=6,
        ).pack(side="right", padx=(6, 0))

        ctk.CTkLabel(
            top,
            text=f" {pose.category} ",
            font=(FONT_FAMILY, 11),
            fg_color=BG_INPUT,
            text_color=TEXT_SECONDARY,
            corner_radius=6,
        ).pack(side="right")

        bottom = ctk.CTkFrame(card, fg_color="transparent")
        bottom.grid(row=1, column=1, sticky="nsew", padx=(0, 10), pady=(0, 10))
        bottom.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(
            bottom,
            text=pose.how_to,
            font=(FONT_FAMILY, 12),
            text_color=TEXT_SECONDARY,
            justify="left",
            wraplength=200,
            anchor="nw",
        ).grid(row=0, column=0, sticky="w")

        test_btn = ctk.CTkButton(
            bottom,
            text="Thử 2s",
            width=64,
            height=26,
            corner_radius=6,
            font=(FONT_FAMILY, 11, "bold"),
            fg_color=ACCENT_INDIGO if is_live else BTN_MUTED,
            hover_color=ACCENT_INDIGO_HOVER,
            state="normal" if is_live else "disabled",
            command=lambda pid=pose.id: self.controller.send_worker_command(f"test:{pid}"),
        )
        test_btn.grid(row=0, column=1, sticky="se", padx=(8, 0))
        self.pose_test_buttons.append(test_btn)
        return card

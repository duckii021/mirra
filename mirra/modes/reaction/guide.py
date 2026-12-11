"""Inline usage guidance owned by the Reaction workspace."""

import tkinter as tk
import customtkinter as ctk
from mirra.modes.base import ModeController
from mirra.ui.theme import (
    ACCENT_INDIGO, ACCENT_INDIGO_HOVER, BG_APP,
    BTN_MUTED, BTN_MUTED_HOVER, FONT_FAMILY, TEXT_PRIMARY, TEXT_SECONDARY,
)


def build_reaction_guide(parent, controller: ModeController) -> ctk.CTkFrame:
    sections = [
        (
            "Bước 1 · Cài Driver Camera Ảo (chỉ cần làm 1 lần trên máy mới)",
            "Để Zoom, Google Meet, Microsoft Teams hoặc Discord nhận diện được luồng hình ảnh từ Mirra, máy Windows cần đăng ký driver UnityCapture (hoặc có sẵn OBS Studio).\n"
            "• Bạn chỉ cần bấm nút 'Cài Driver ngay' bên dưới (hoặc chạy driver\\install_driver.bat với quyền Administrator).\n"
            "• Lưu ý quan trọng: Sau khi cài, KHÔNG xoá hoặc di chuyển thư mục chứa Mirra.exe / driver khi chưa chạy 'Gỡ Driver'.\n"
            "• Nếu máy không có quyền Admin, bạn vẫn dùng được nút 'Preview (Xem trước)' bình thường.",
            True,
        ),
        (
            "Bước 2 · Hiệu chỉnh khuôn mặt cho chế độ Reaction (7 giây)",
            "Trong chế độ Reaction, bấm 'Hiệu chỉnh ngay (7s)' để học ngưỡng biểu cảm riêng của bạn. Ngồi thẳng nhìn webcam với gương mặt bình thường trong 7 giây (chớp mắt thoải mái, không nói hoặc nhăn mặt).\n"
            "Kết quả sẽ tự lưu vào file calibration_reaction.json ngay cạnh file Mirra.exe để từ lần sau mở lên là bắt biểu cảm chuẩn luôn.",
            False,
        ),
        (
            "Bước 3 · Dùng thử Preview & Bật Camera Ảo trong Zoom / Google Meet",
            "• Trong chế độ Reaction, bấm 'Chạy Preview' để xem nhận diện biểu cảm và vị trí meme ngay trên máy; Preview không phát ra camera ảo.\n"
            "• Khi sẵn sàng họp, bấm 'Bật Camera Ảo' TRƯỚC KHI mở Zoom / Meet / Discord (vì các app họp chỉ quét danh sách thiết bị video lúc khởi động).\n"
            "• Trong Zoom / Google Meet / Discord: vào Settings → Video → Camera và chọn 'Unity Video Capture' (hoặc 'OBS Virtual Camera').",
            False,
        ),
        (
            "Phím tắt trên cửa sổ xem trước & cách tự thay ảnh Meme",
            "• Phím [q] hoặc bấm nút X cửa sổ xem trước: Dừng phiên đang chạy.\n"
            "• Phím [d]: Bật / tắt lớp thông số kỹ thuật (HUD).\n"
            "• Phím [c]: Đo hiệu chỉnh lại khuôn mặt.\n"
            "• Phím [1]–[9], [0], [-], [=], [[], []]: Ép hiện thử từng meme trong 2 giây.\n"
            "• Thay meme riêng: Mở thư mục assets/reaction/ và thay file trùng tên pose (hỗ trợ .png, .jpg, .jpeg và .gif động).",
            False,
        ),
        (
            "Xử lý sự cố thường gặp",
            "• Không mở được webcam: Đổi sang Camera 1 / Camera 2 ở thanh tùy chọn (hoặc bấm 'Tìm Cam'), đóng các app khác đang chiếm webcam, và kiểm tra Windows Settings → Privacy & security → Camera.\n"
            "• Zoom/Meet không hiện 'Unity Video Capture': Hãy đảm bảo bạn đã cài driver (xem badge góc trên phải màu xanh), bật 'Bật Camera Ảo' rồi mới mở lại Zoom/Meet.",
            False,
        ),
    ]

    return ReactionGuide(parent, controller, sections)


class ReactionGuide(ctk.CTkFrame):
    """One native text surface reflows and paints the full guide as a document."""

    def __init__(self, parent, controller: ModeController, sections):
        super().__init__(parent, fg_color="transparent", corner_radius=0)
        self.grid_columnconfigure(0, weight=1)
        self.grid_rowconfigure(0, weight=1)
        self._fit_job = None
        self._last_text_width = None
        self._actions = None
        self.document = tk.Text(
            self, wrap="word", bg=BG_APP, fg=TEXT_SECONDARY,
            borderwidth=0, highlightthickness=0, padx=0, pady=0,
            cursor="arrow", takefocus=False, exportselection=False,
        )
        self.scrollbar = ctk.CTkScrollbar(self, command=self.document.yview)
        self.scrollbar.grid(row=0, column=1, sticky="ns")
        self.document.configure(yscrollcommand=self.scrollbar.set)
        self._style_document()
        for title, body, with_driver_buttons in sections:
            self.document.insert("end", title + "\n", "heading")
            self.document.insert("end", body + "\n\n", "body")
            if with_driver_buttons:
                buttons = ctk.CTkFrame(self.document, fg_color=BG_APP, corner_radius=0)
                self.install_driver_button = ctk.CTkButton(
                    buttons, text="Cài Driver ngay", width=136, height=32,
                    corner_radius=8, font=(FONT_FAMILY, 12, "bold"),
                    fg_color=ACCENT_INDIGO, hover_color=ACCENT_INDIGO_HOVER,
                    command=controller.install_virtual_camera_driver,
                )
                self.install_driver_button.pack(side="left", padx=(0, 8))
                self.uninstall_driver_button = ctk.CTkButton(
                    buttons, text="Gỡ Driver", width=110, height=32,
                    corner_radius=8, font=(FONT_FAMILY, 12, "bold"),
                    fg_color=BTN_MUTED, hover_color=BTN_MUTED_HOVER,
                    command=controller.uninstall_virtual_camera_driver,
                )
                self.uninstall_driver_button.pack(side="left")
                self.document.window_create("end", window=buttons)
                self.document.insert("end", "\n\n")
        self.document.configure(state="disabled")
        self.document.bind("<Configure>", self._on_document_resize)
        for sequence in ("<MouseWheel>", "<Button-4>", "<Button-5>"):
            self.document.bind(sequence, self._forward_wheel)
        self._wheel_bindings = {
            sequence: self.winfo_toplevel().bind(sequence, self._wheel_over_child, add="+")
            for sequence in ("<MouseWheel>", "<Button-4>", "<Button-5>")
        }
        self._queue_fit()

    def set_actions(self, actions: ctk.CTkFrame) -> None:
        self._actions = actions
        actions.grid_propagate(False)
        self.document.configure(state="normal")
        self.document.insert("1.0", "\n\n")
        self.document.window_create("1.0", window=actions, align="top")
        self.document.configure(state="disabled")
        self._queue_fit()

    def _style_document(self):
        self.document.configure(font=self._apply_font_scaling((FONT_FAMILY, 12)))
        self.document.tag_configure(
            "heading", font=self._apply_font_scaling((FONT_FAMILY, 15, "bold")),
            foreground=TEXT_PRIMARY, spacing3=self._apply_widget_scaling(6),
            lmargin1=self._apply_widget_scaling(16), lmargin2=self._apply_widget_scaling(16),
            rmargin=self._apply_widget_scaling(16),
        )
        self.document.tag_configure(
            "body", spacing3=self._apply_widget_scaling(4),
            lmargin1=self._apply_widget_scaling(16), lmargin2=self._apply_widget_scaling(16),
            rmargin=self._apply_widget_scaling(16),
        )
        self.document.grid(row=0, column=0, sticky="nsew")

    def _set_scaling(self, *args, **kwargs):
        super()._set_scaling(*args, **kwargs)
        if hasattr(self, "document"):
            self._last_text_width = None
            self._style_document()
            self._queue_fit()

    def _on_document_resize(self, event):
        if event.width != self._last_text_width:
            self._last_text_width = event.width
            self._queue_fit()

    def _queue_fit(self):
        if self._fit_job is None:
            self._fit_job = self.after_idle(self._fit_document)

    def _fit_document(self):
        self._fit_job = None
        if self._actions is not None:
            width = max(200, self._reverse_widget_scaling(self.document.winfo_width() - 4))
            cards = [child for child in self._actions.winfo_children() if isinstance(child, ctk.CTkFrame)]
            height = self._reverse_widget_scaling(max(card.winfo_reqheight() for card in cards))
            self._actions.configure(width=width, height=height)

    def _forward_wheel(self, event):
        if event.num in (4, 5):
            pixels = -40 if event.num == 4 else 40
        else:
            pixels = -round(event.delta / 3)
        self.document.yview_scroll(pixels, "pixels")
        return "break"

    def _wheel_over_child(self, event):
        widget = event.widget
        while widget is not None:
            if isinstance(widget, (ctk.CTkScrollbar, ctk.CTkSlider, ctk.CTkTextbox)):
                return
            if widget is self:
                return self._forward_wheel(event)
            widget = getattr(widget, "master", None)

    def destroy(self):
        for sequence, binding in self._wheel_bindings.items():
            self.winfo_toplevel().unbind(sequence, binding)
        if self._fit_job is not None:
            self.after_cancel(self._fit_job)
            self._fit_job = None
        super().destroy()

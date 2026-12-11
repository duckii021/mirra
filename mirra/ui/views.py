"""Mode workspace interface and fallback workspace."""

import customtkinter as ctk
from mirra.modes.base import ModeController, ModeSpec
from mirra.ui.theme import (
    ACCENT_INDIGO,
    ACCENT_INDIGO_HOVER,
    ACCENT_SKY,
    ACCENT_SKY_HOVER,
    BG_CARD,
    BORDER,
    FONT_FAMILY,
    TEXT_PRIMARY,
    TEXT_SECONDARY,
)


class ModeView(ctk.CTkFrame):
    """Common hooks the shell uses; custom modes own their widgets and state."""
    log_height = 160

    def set_running(self, running: bool, action: str | None) -> None:
        raise NotImplementedError

    def set_status(self, text: str, color: str) -> None:
        raise NotImplementedError


class GenericModeView(ModeView):
    """Preview/virtual-camera controls for modes without a custom view."""

    def __init__(self, parent, controller: ModeController, mode: ModeSpec):
        super().__init__(parent, fg_color="transparent")
        self.grid_columnconfigure(0, weight=1)
        card = ctk.CTkFrame(self, fg_color=BG_CARD, corner_radius=14, border_width=1, border_color=BORDER)
        card.grid(row=0, column=0, sticky="ew")
        card.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(card, text=mode.name, font=(FONT_FAMILY, 16, "bold"), text_color=TEXT_PRIMARY, anchor="w").grid(
            row=0, column=0, sticky="w", padx=16, pady=(14, 4)
        )
        ctk.CTkLabel(card, text=mode.tagline, font=(FONT_FAMILY, 12), text_color=TEXT_SECONDARY, anchor="w").grid(
            row=1, column=0, sticky="w", padx=16, pady=(0, 14)
        )

        btns = ctk.CTkFrame(card, fg_color="transparent")
        btns.grid(row=2, column=0, sticky="w", padx=16, pady=(0, 16))
        self.calibrate_btn = None
        if mode.supports_calibration:
            self.calibrate_btn = ctk.CTkButton(
                btns, text="Hiệu chỉnh", command=lambda: controller.start_mode(mode.id, "calibrate")
            )
            self.calibrate_btn.pack(side="left", padx=(0, 8))
        self.preview_btn = ctk.CTkButton(
            btns,
            text="Chạy Preview",
            width=140,
            height=36,
            corner_radius=10,
            font=(FONT_FAMILY, 13, "bold"),
            fg_color=ACCENT_SKY,
            hover_color=ACCENT_SKY_HOVER,
            command=lambda: controller.start_mode(mode.id, "preview"),
        )
        self.preview_btn.pack(side="left", padx=(0, 8))
        self.vcam_btn = ctk.CTkButton(
            btns,
            text="Bật Camera Ảo",
            width=150,
            height=36,
            corner_radius=10,
            font=(FONT_FAMILY, 13, "bold"),
            fg_color=ACCENT_INDIGO,
            hover_color=ACCENT_INDIGO_HOVER,
            command=lambda: controller.start_mode(mode.id, "vcam"),
        )
        self.vcam_btn.pack(side="left")
        self.stop_btn = ctk.CTkButton(btns, text="Dừng", command=controller.stop_worker)
        self.stop_btn.pack(side="left", padx=(8, 0))
        self.status_label = ctk.CTkLabel(self, text="Sẵn sàng", anchor="w")
        self.status_label.grid(row=1, column=0, sticky="ew", pady=10)


    def set_running(self, running, action):
        if self.calibrate_btn is not None:
            self.calibrate_btn.configure(state="disabled" if running else "normal")
        self.preview_btn.configure(state="disabled" if running else "normal")
        self.vcam_btn.configure(state="disabled" if running else "normal")
        self.stop_btn.configure(state="normal" if running else "disabled")

    def set_status(self, text, color):
        self.status_label.configure(text=text, text_color=color)

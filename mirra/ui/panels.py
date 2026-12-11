"""Shared sidebar, header, hardware/log panel and guide builders."""

import customtkinter as ctk
from PIL import Image
from .images import _find_build_asset
from mirra.ui.theme import (
    ACCENT_INDIGO,
    ACCENT_INDIGO_HOVER,
    BADGE_LIVE_BG,
    BADGE_LIVE_FG,
    BG_CARD,
    BG_CARD_ALT,
    BG_HEADER,
    BG_INPUT,
    BG_SIDEBAR,
    BORDER,
    BTN_MUTED,
    BTN_MUTED_HOVER,
    FONT_FAMILY,
    MONO_FAMILY,
    TEXT_MUTED,
    TEXT_PRIMARY,
    TEXT_SECONDARY,
)


def build_sidebar(app):
    sidebar = ctk.CTkFrame(app, fg_color=BG_SIDEBAR, width=228, corner_radius=0, border_width=1, border_color=BORDER)
    sidebar.grid(row=0, column=0, sticky="nsew")
    sidebar.grid_propagate(False)
    sidebar.grid_columnconfigure(0, weight=1)
    sidebar.grid_rowconfigure(4, weight=1)

    # Brand Header
    brand = ctk.CTkFrame(sidebar, fg_color="transparent")
    brand.grid(row=0, column=0, sticky="ew", padx=16, pady=(18, 12))

    top_brand = ctk.CTkFrame(brand, fg_color="transparent")
    top_brand.pack(fill="x")

    logo_path = _find_build_asset("logo.png")
    if logo_path:
        try:
            pil_logo = Image.open(logo_path).convert("RGBA")
            app._logo_img = ctk.CTkImage(light_image=pil_logo, dark_image=pil_logo, size=(36, 36))
            ctk.CTkLabel(top_brand, text="", image=app._logo_img).pack(side="left", padx=(0, 10))
        except Exception:
            pass

    name_col = ctk.CTkFrame(top_brand, fg_color="transparent")
    name_col.pack(side="left", fill="x")

    title_line = ctk.CTkFrame(name_col, fg_color="transparent")
    title_line.pack(anchor="w")
    ctk.CTkLabel(title_line, text="Mirra", font=(FONT_FAMILY, 21, "bold"), text_color=TEXT_PRIMARY).pack(side="left")
    ctk.CTkLabel(
        title_line,
        text="  Portable  ",
        font=(FONT_FAMILY, 10, "bold"),
        fg_color=BADGE_LIVE_BG,
        text_color=BADGE_LIVE_FG,
        corner_radius=7,
    ).pack(side="left", padx=(8, 0))

    ctk.CTkLabel(
        name_col,
        text="Studio hiệu ứng hình ảnh",
        font=(FONT_FAMILY, 11),
        text_color=TEXT_SECONDARY,
    ).pack(anchor="w", pady=(1, 0))

    ctk.CTkFrame(sidebar, fg_color=BORDER, height=1).grid(row=1, column=0, sticky="ew", padx=14, pady=(2, 12))

    # App Modes List
    ctk.CTkLabel(
        sidebar,
        text="CHẾ ĐỘ ỨNG DỤNG",
        font=(FONT_FAMILY, 10, "bold"),
        text_color=TEXT_MUTED,
        anchor="w",
    ).grid(row=2, column=0, sticky="ew", padx=18, pady=(0, 6))

    modes_list = ctk.CTkFrame(sidebar, fg_color="transparent")
    modes_list.grid(row=3, column=0, sticky="new", padx=12)
    modes_list.grid_columnconfigure(0, weight=1)

    for idx, mode in enumerate(app.mode_specs):
        btn = ctk.CTkButton(
            modes_list,
            text=f"  {mode.name}",
            height=40,
            corner_radius=10,
            anchor="w",
            font=(FONT_FAMILY, 13, "bold"),
            fg_color="transparent",
            hover_color=BG_CARD_ALT,
            text_color=TEXT_PRIMARY,
            command=lambda mid=mode.id: app._select_nav(mid),
        )
        btn.grid(row=idx, column=0, sticky="ew", pady=(0, 6))
        app.sidebar_buttons[mode.id] = btn

    # Bottom Guide + Footer
    bottom = ctk.CTkFrame(sidebar, fg_color="transparent")
    bottom.grid(row=5, column=0, sticky="ew", padx=12, pady=(8, 16))
    bottom.grid_columnconfigure(0, weight=1)

    ctk.CTkFrame(bottom, fg_color=BORDER, height=1).grid(row=0, column=0, sticky="ew", padx=2, pady=(0, 10))

    guide_btn = ctk.CTkButton(
        bottom,
        text="  Hướng dẫn sử dụng",
        height=38,
        corner_radius=10,
        anchor="w",
        font=(FONT_FAMILY, 13, "bold"),
        fg_color="transparent",
        hover_color=BG_CARD_ALT,
        text_color=TEXT_SECONDARY,
        command=lambda: app._select_nav("guide"),
    )
    guide_btn.grid(row=1, column=0, sticky="ew")
    app.sidebar_buttons["guide"] = guide_btn

    ctk.CTkLabel(
        bottom,
        text=f"{len(app.mode_specs)} chế độ sẵn sàng",
        font=(FONT_FAMILY, 11),
        text_color=TEXT_MUTED,
        anchor="w",
    ).grid(row=2, column=0, sticky="ew", padx=8, pady=(10, 0))


def build_header(app):
    header = ctk.CTkFrame(app.right_area, fg_color=BG_HEADER, corner_radius=12, border_width=1, border_color=BORDER)
    header.grid(row=0, column=0, sticky="ew")
    header.grid_columnconfigure(0, weight=1)

    title_col = ctk.CTkFrame(header, fg_color="transparent")
    title_col.grid(row=0, column=0, sticky="w", padx=16, pady=12)

    app.header_title = ctk.CTkLabel(
        title_col, text=app.get_mode(app.active_mode_id).name, font=(FONT_FAMILY, 19, "bold"), text_color=TEXT_PRIMARY, anchor="w"
    )
    app.header_title.pack(anchor="w")

    app.header_subtitle = ctk.CTkLabel(
        title_col,
        text=app.get_mode(app.active_mode_id).tagline,
        font=(FONT_FAMILY, 12),
        text_color=TEXT_SECONDARY,
        anchor="w",
    )
    app.header_subtitle.pack(anchor="w", pady=(2, 0))

    badges = ctk.CTkFrame(header, fg_color="transparent")
    badges.grid(row=0, column=1, sticky="e", padx=16, pady=12)

    app.calib_badge = ctk.CTkLabel(
        badges,
        text="Khuôn mặt: ...",
        font=(FONT_FAMILY, 12, "bold"),
        corner_radius=10,
        padx=12,
        pady=6,
    )
    app.calib_badge.pack(side="left", padx=(0, 8))

    app.driver_badge = ctk.CTkLabel(
        badges,
        text="Driver: ...",
        font=(FONT_FAMILY, 12, "bold"),
        corner_radius=10,
        padx=12,
        pady=6,
    )
    app.driver_badge.pack(side="left", padx=(0, 8))

    app.install_driver_btn = ctk.CTkButton(
        badges,
        text="Cài Driver",
        width=96,
        height=30,
        corner_radius=10,
        font=(FONT_FAMILY, 12, "bold"),
        fg_color=BTN_MUTED,
        hover_color=BTN_MUTED_HOVER,
        border_width=1,
        border_color=BORDER,
        command=app._install_driver_async,
    )
    app.install_driver_btn.pack(side="left")


def build_shared_bottom_panel(app):
    app.shared_panel = ctk.CTkFrame(app.right_area, fg_color="transparent")
    app.shared_panel.grid(row=2, column=0, sticky="nsew", pady=(10, 0))
    app.shared_panel.grid_columnconfigure(0, weight=1)
    app.shared_panel.grid_rowconfigure(1, weight=1)

    # Row 0: Shared Hardware Settings Bar
    settings = ctk.CTkFrame(app.shared_panel, fg_color=BG_CARD, corner_radius=12, border_width=1, border_color=BORDER)
    settings.grid(row=0, column=0, sticky="ew", pady=(0, 10))

    left_opts = ctk.CTkFrame(settings, fg_color="transparent")
    left_opts.pack(side="left", padx=12, pady=8)

    ctk.CTkLabel(left_opts, text="Webcam:", font=(FONT_FAMILY, 12, "bold"), text_color=TEXT_SECONDARY).pack(
        side="left", padx=(0, 6)
    )
    app.camera_menu = ctk.CTkOptionMenu(
        left_opts,
        values=app.camera_options,
        variable=app.camera_var,
        width=135,
        height=30,
        corner_radius=8,
        fg_color=BG_INPUT,
        button_color=BTN_MUTED,
        button_hover_color=BTN_MUTED_HOVER,
        font=(FONT_FAMILY, 12),
    )
    app.camera_menu.pack(side="left", padx=(0, 6))

    app.probe_cam_btn = ctk.CTkButton(
        left_opts,
        text="Tìm Cam",
        width=72,
        height=30,
        corner_radius=8,
        font=(FONT_FAMILY, 12, "bold"),
        fg_color=BTN_MUTED,
        hover_color=BTN_MUTED_HOVER,
        command=app._probe_cameras_async,
    )
    app.probe_cam_btn.pack(side="left", padx=(0, 14))

    ctk.CTkLabel(left_opts, text="Độ phân giải:", font=(FONT_FAMILY, 12, "bold"), text_color=TEXT_SECONDARY).pack(
        side="left", padx=(0, 6)
    )
    app.size_menu = ctk.CTkOptionMenu(
        left_opts,
        values=["1280x720 (HD)", "640x480 (Nhẹ máy)"],
        variable=app.size_var,
        width=145,
        height=30,
        corner_radius=8,
        fg_color=BG_INPUT,
        button_color=BTN_MUTED,
        button_hover_color=BTN_MUTED_HOVER,
        font=(FONT_FAMILY, 12),
    )
    app.size_menu.pack(side="left", padx=(0, 14))

    app.mirror_switch = ctk.CTkSwitch(
        left_opts,
        text="Lật gương (Mirror)",
        variable=app.mirror_var,
        font=(FONT_FAMILY, 12, "bold"),
        text_color=TEXT_PRIMARY,
        progress_color=ACCENT_INDIGO,
    )
    app.mirror_switch.pack(side="left")

    right_opts = ctk.CTkFrame(settings, fg_color="transparent")
    right_opts.pack(side="right", padx=12, pady=8)
    app.open_assets_btn = ctk.CTkButton(
        right_opts,
        text="Mở assets/reaction/",
        width=148,
        height=30,
        corner_radius=8,
        font=(FONT_FAMILY, 12, "bold"),
        fg_color=BTN_MUTED,
        hover_color=BTN_MUTED_HOVER,
        command=app._open_assets_folder,
    )
    app.open_assets_btn.pack(side="right")

    # Row 1: Shared Live Log Console
    log_card = ctk.CTkFrame(app.shared_panel, fg_color=BG_CARD, corner_radius=12, border_width=1, border_color=BORDER)
    log_card.grid(row=1, column=0, sticky="nsew")
    log_card.grid_columnconfigure(0, weight=1)
    log_card.grid_rowconfigure(1, weight=1)

    log_head = ctk.CTkFrame(log_card, fg_color="transparent")
    log_head.grid(row=0, column=0, sticky="ew", padx=14, pady=(10, 6))
    ctk.CTkLabel(log_head, text="Nhật ký hoạt động (Logs)", font=(FONT_FAMILY, 13, "bold"), text_color=TEXT_PRIMARY).pack(
        side="left"
    )
    ctk.CTkLabel(
        log_head,
        text="Hiển thị trạng thái webcam, model, virtual camera và lỗi chi tiết",
        font=(FONT_FAMILY, 11),
        text_color=TEXT_MUTED,
    ).pack(side="left", padx=(10, 0))

    log_btns = ctk.CTkFrame(log_head, fg_color="transparent")
    log_btns.pack(side="right")
    ctk.CTkButton(
        log_btns,
        text="Sao chép",
        width=74,
        height=26,
        corner_radius=6,
        font=(FONT_FAMILY, 11, "bold"),
        fg_color=BTN_MUTED,
        hover_color=BTN_MUTED_HOVER,
        command=app._copy_logs,
    ).pack(side="left", padx=(0, 6))
    ctk.CTkButton(
        log_btns,
        text="Xoá Log",
        width=70,
        height=26,
        corner_radius=6,
        font=(FONT_FAMILY, 11, "bold"),
        fg_color=BTN_MUTED,
        hover_color=BTN_MUTED_HOVER,
        command=app._clear_logs,
    ).pack(side="left")

    app.log_box = ctk.CTkTextbox(
        log_card,
        fg_color=BG_INPUT,
        text_color=TEXT_PRIMARY,
        font=(MONO_FAMILY, 12),
        corner_radius=8,
        border_width=1,
        border_color=BORDER,
        wrap="word",
        height=160,
    )
    app.log_box.grid(row=1, column=0, sticky="nsew", padx=14, pady=(0, 12))
    app.log_box.tag_config("info", foreground="#CBD5E1")
    app.log_box.tag_config("ok", foreground="#34D399")
    app.log_box.tag_config("warn", foreground="#FBBF24")
    app.log_box.tag_config("err", foreground="#F87171")
    app.log_box.tag_config("dim", foreground="#64748B")
    app.log_box.configure(state="disabled")


def build_guide_view(app):
    scroll = ctk.CTkScrollableFrame(
        app.guide_frame, fg_color=BG_INPUT, corner_radius=12, border_width=1, border_color=BORDER
    )
    scroll.pack(fill="both", expand=True)
    scroll.grid_columnconfigure(0, weight=1)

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
            "Mỗi người có cấu trúc khuôn mặt nghỉ (resting face) khác nhau. Trong chế độ Reaction, bấm 'Hiệu chỉnh ngay (7s)', ngồi thẳng nhìn webcam với gương mặt bình thường trong 7 giây (chớp mắt thoải mái, không nói hoặc nhăn mặt).\n"
            "Kết quả sẽ tự lưu vào file calibration_reaction.json ngay cạnh file Mirra.exe để từ lần sau mở lên là bắt biểu cảm chuẩn luôn.",
            False,
        ),
        (
            "Bước 3 · Dùng thử Preview & Bật Camera Ảo trong Zoom / Google Meet",
            "• Bấm 'Chạy Preview' để thử trước biểu cảm và vị trí meme trên đầu.\n"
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

    for row_idx, (title, body, with_driver_btns) in enumerate(sections):
        card = ctk.CTkFrame(scroll, fg_color=BG_CARD, corner_radius=12, border_width=1, border_color=BORDER)
        card.grid(row=row_idx, column=0, sticky="ew", padx=12, pady=8)
        card.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(card, text=title, font=(FONT_FAMILY, 15, "bold"), text_color=TEXT_PRIMARY, anchor="w").grid(
            row=0, column=0, sticky="w", padx=16, pady=(14, 6)
        )
        ctk.CTkLabel(
            card,
            text=body,
            font=(FONT_FAMILY, 12),
            text_color=TEXT_SECONDARY,
            justify="left",
            wraplength=760,
            anchor="w",
        ).grid(row=1, column=0, sticky="w", padx=16, pady=(0, 12))

        if with_driver_btns:
            btn_row = ctk.CTkFrame(card, fg_color="transparent")
            btn_row.grid(row=2, column=0, sticky="w", padx=16, pady=(0, 14))
            ctk.CTkButton(
                btn_row,
                text="Cài Driver ngay",
                width=136,
                height=32,
                corner_radius=8,
                font=(FONT_FAMILY, 12, "bold"),
                fg_color=ACCENT_INDIGO,
                hover_color=ACCENT_INDIGO_HOVER,
                command=app._install_driver_async,
            ).pack(side="left", padx=(0, 8))
            ctk.CTkButton(
                btn_row,
                text="Gỡ Driver",
                width=110,
                height=32,
                corner_radius=8,
                font=(FONT_FAMILY, 12, "bold"),
                fg_color=BTN_MUTED,
                hover_color=BTN_MUTED_HOVER,
                command=app._uninstall_driver_async,
            ).pack(side="left")

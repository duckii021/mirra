"""D3D11 shader composition via Qt QRhi. All calls belong to the creating thread."""
from pathlib import Path
import struct
import threading
import time

import cv2
import numpy as np
from PySide6 import QtCore as C, QtGui as G, QtQuick as Q


class GpuCompositor:
    def __init__(self, size: tuple[int, int], mask_size: tuple[int, int]):
        self.thread = threading.get_ident()
        self.size = size
        self.resources = []
        self.control = None
        self.window = None
        self.closed = False
        self.app = G.QGuiApplication.instance() or G.QGuiApplication([])
        Q.QQuickWindow.setGraphicsApi(Q.QSGRendererInterface.GraphicsApi.Direct3D11)
        self.control = Q.QQuickRenderControl()
        self.window = Q.QQuickWindow(self.control)
        try:
            if not self.control.initialize():
                raise RuntimeError('Không khởi tạo được GPU D3D11; kiểm tra driver đồ họa.')
            self.rhi = self.control.rhi()
            limit = self.rhi.resourceLimit(G.QRhi.ResourceLimit.TextureSizeMax)
            if max(size) > limit:
                raise ValueError(f'Độ phân giải vượt giới hạn GPU ({limit}px).')
            self.camera = self._texture(size, G.QRhiTexture.Format.RGBA8)
            self.mask = self._texture(mask_size, G.QRhiTexture.Format.R8)
            self.outputs = [self._texture(size, G.QRhiTexture.Format.RGBA8, True) for _ in range(3)]
            self.targets = [self._target(texture) for texture in self.outputs]
            self.window.setRenderTarget(Q.QQuickRenderTarget.fromRhiRenderTarget(self.targets[-1]))
            self.window.setGeometry(0, 0, *size)
            self.sampler = self.rhi.newSampler(G.QRhiSampler.Filter.Linear, G.QRhiSampler.Filter.Linear,
                G.QRhiSampler.Filter.None_, G.QRhiSampler.AddressMode.ClampToEdge, G.QRhiSampler.AddressMode.ClampToEdge)
            self._created(self.sampler)
            self.uniforms, self.bindings, self.pipelines = [], [], []
            for index, textures in enumerate([(self.camera,), (self.outputs[0],), (self.camera, self.outputs[1], self.mask)]):
                self._pipeline(index, textures)
        except Exception:
            self.close()
            raise

    def _created(self, resource):
        self.resources.append(resource)
        if not resource.create():
            raise RuntimeError('GPU không tạo được tài nguyên cho Fog Mirror.')
        return resource

    def _texture(self, size, fmt, target=False):
        flags = (G.QRhiTexture.Flag.RenderTarget | G.QRhiTexture.Flag.UsedAsTransferSource) if target else G.QRhiTexture.Flag(0)
        return self._created(self.rhi.newTexture(fmt, C.QSize(*size), 1, flags))

    def _target(self, texture):
        target = self.rhi.newTextureRenderTarget(G.QRhiTextureRenderTargetDescription(G.QRhiColorAttachment(texture)))
        descriptor = target.newCompatibleRenderPassDescriptor()
        self.resources.append(descriptor)
        target.setRenderPassDescriptor(descriptor)
        return self._created(target)

    def _pipeline(self, index, textures):
        uniform = self._created(self.rhi.newBuffer(G.QRhiBuffer.Type.Dynamic, G.QRhiBuffer.UsageFlag.UniformBuffer, 16))
        bindings = self.rhi.newShaderResourceBindings()
        stage = G.QRhiShaderResourceBinding.StageFlag.FragmentStage
        entries = [G.QRhiShaderResourceBinding.uniformBuffer(0, stage, uniform)]
        entries += [G.QRhiShaderResourceBinding.sampledTexture(i + 1, stage, texture, self.sampler) for i, texture in enumerate(textures)]
        bindings.setBindings(entries)
        self._created(bindings)
        folder = Path(__file__).parent / 'shaders'
        vertex = G.QShader.fromSerialized(C.QByteArray((folder / 'fullscreen.vert.qsb').read_bytes()))
        fragment = G.QShader.fromSerialized(C.QByteArray((folder / ('compose.frag.qsb' if index == 2 else 'blur.frag.qsb')).read_bytes()))
        pipeline = self.rhi.newGraphicsPipeline()
        pipeline.setShaderStages([G.QRhiShaderStage(G.QRhiShaderStage.Type.Vertex, vertex),
                                  G.QRhiShaderStage(G.QRhiShaderStage.Type.Fragment, fragment)])
        pipeline.setTopology(G.QRhiGraphicsPipeline.Topology.Triangles)
        pipeline.setShaderResourceBindings(bindings)
        pipeline.setRenderPassDescriptor(self.targets[index].renderPassDescriptor())
        self._created(pipeline)
        self.uniforms.append(uniform)
        self.bindings.append(bindings)
        self.pipelines.append(pipeline)

    def render(self, frame_bgr: np.ndarray, mask: np.ndarray, density: float, blur: float, whiteness: float) -> np.ndarray:
        if self.closed or threading.get_ident() != self.thread:
            raise RuntimeError('GPU renderer must run on its owning thread')
        width, height = self.size
        if frame_bgr.shape != (height, width, 3):
            raise ValueError('Camera frame dimensions changed; restart with the actual camera format.')
        rgba = cv2.cvtColor(frame_bgr, cv2.COLOR_BGR2RGBA)
        mask_bytes = np.ascontiguousarray(np.clip(mask * 255, 0, 255).astype(np.uint8))
        self.control.beginFrame()
        try:
            command = self.control.commandBuffer()
            updates = self.rhi.nextResourceUpdateBatch()
            updates.uploadTexture(self.camera, G.QImage(rgba.data, width, height, rgba.strides[0], G.QImage.Format.Format_RGBA8888))
            mh, mw = mask_bytes.shape
            updates.uploadTexture(self.mask, G.QImage(mask_bytes.data, mw, mh, mask_bytes.strides[0], G.QImage.Format.Format_Grayscale8))
            parameters = [(1 / width, 0., blur / 3, 0.), (0., 1 / height, blur / 3, 0.), (density, whiteness, 0., 0.)]
            for uniform, values in zip(self.uniforms, parameters):
                updates.updateDynamicBuffer(uniform, 0, struct.pack('4f', *values))
            for index, target in enumerate(self.targets):
                command.beginPass(target, G.QColor('black'), G.QRhiDepthStencilClearValue(1, 0), updates if index == 0 else None)
                command.setGraphicsPipeline(self.pipelines[index])
                command.setViewport(G.QRhiViewport(0, 0, width, height))
                command.setShaderResources(self.bindings[index])
                command.draw(3)
                command.endPass()
            result = G.QRhiReadbackResult()
            readback = self.rhi.nextResourceUpdateBatch()
            readback.readBackTexture(G.QRhiReadbackDescription(self.outputs[-1]), result)
            command.resourceUpdate(readback)
            start = time.perf_counter()
        finally:
            self.control.endFrame()
        self.rhi.finish()
        self.readback_ms = (time.perf_counter() - start) * 1000
        raw = np.frombuffer(bytes(result.data), np.uint8).reshape(height, width, 4)
        return cv2.cvtColor(raw, cv2.COLOR_RGBA2BGR)

    def close(self) -> None:
        if self.closed: return
        self.closed = True
        for resource in reversed(self.resources):
            resource.destroy()
        self.resources.clear()
        if self.control is not None:
            self.control.invalidate()

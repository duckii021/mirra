"""Measure real D3D11 shader composition and readback; never records camera media."""
import argparse
import json
from pathlib import Path
import statistics
import subprocess
import sys
import time

import numpy as np
from PySide6 import QtCore as C, QtGui as G, QtQuick as Q

VERTEX = """#version 450
layout(location=0) out vec2 uv;
void main() {
    vec2 p[3] = vec2[](vec2(-1,1),vec2(3,1),vec2(-1,-3));
    vec2 t[3] = vec2[](vec2(0,0),vec2(2,0),vec2(0,2));
    gl_Position=vec4(p[gl_VertexIndex],0,1); uv=t[gl_VertexIndex];
}
"""
BLUR = """#version 450
layout(location=0) in vec2 uv;
layout(location=0) out vec4 color;
layout(std140,binding=0) uniform Params { vec4 p; };
layout(binding=1) uniform sampler2D source;
void main() {
 vec2 d=p.xy*p.z;
 color=texture(source,uv)*0.227027;
 color+=(texture(source,uv+d*1.384615)+texture(source,uv-d*1.384615))*0.316216;
 color+=(texture(source,uv+d*3.230769)+texture(source,uv-d*3.230769))*0.070270;
}
"""
COMPOSE = """#version 450
layout(location=0) in vec2 uv;
layout(location=0) out vec4 color;
layout(std140,binding=0) uniform Params { vec4 p; };
layout(binding=1) uniform sampler2D source;
layout(binding=2) uniform sampler2D blurred;
layout(binding=3) uniform sampler2D mask;
void main() {
 vec3 original=texture(source,uv).rgb;
 vec3 fog=texture(blurred,uv).rgb*p.z;
 float gray=dot(fog,vec3(0.2126,0.7152,0.0722));
 fog=mix(vec3(gray),fog,0.82);
 fog=mix(fog,vec3(242.0,238.0,231.0)/255.0,p.y);
 color=vec4(mix(original,fog,texture(mask,uv).r*p.x),1);
}
"""


def bake(folder: Path) -> dict[str, Path]:
    folder.mkdir(parents=True, exist_ok=True)
    qsb = Path(G.__file__).parent / 'qsb.exe'
    if not qsb.is_file():
        raise RuntimeError('Qt Shader Baker is required at build time')
    result = {}
    for name, source in [('fullscreen.vert', VERTEX), ('blur.frag', BLUR), ('compose.frag', COMPOSE)]:
        path = folder / name
        path.write_text(source, encoding='utf-8')
        output = path.with_suffix(path.suffix + '.qsb')
        subprocess.run([str(qsb), '--hlsl', '50', '-o', str(output), str(path)],
                       check=True, capture_output=True, timeout=30)
        result[name] = output
    return result


class ProbeRenderer:
    def __init__(self, size: tuple[int, int], shaders: dict[str, Path]):
        import struct
        self.struct = struct
        self.size = size
        Q.QQuickWindow.setGraphicsApi(Q.QSGRendererInterface.GraphicsApi.Direct3D11)
        self.control = Q.QQuickRenderControl()
        self.window = Q.QQuickWindow(self.control)
        if not self.control.initialize():
            raise RuntimeError('Cannot initialize D3D11')
        self.rhi = self.control.rhi()
        self.resources = []
        self.camera = self.texture(size)
        self.mask = self.texture(size)
        self.horizontal = self.texture(size, True)
        self.vertical = self.texture(size, True)
        self.output = self.texture(size, True)
        self.targets = [self.target(t) for t in [self.horizontal, self.vertical, self.output]]
        self.window.setRenderTarget(Q.QQuickRenderTarget.fromRhiRenderTarget(self.targets[-1]))
        self.window.setGeometry(0, 0, *size)
        self.sampler = self.rhi.newSampler(G.QRhiSampler.Filter.Linear, G.QRhiSampler.Filter.Linear,
            G.QRhiSampler.Filter.None_, G.QRhiSampler.AddressMode.ClampToEdge, G.QRhiSampler.AddressMode.ClampToEdge)
        self.sampler.create()
        self.resources.append(self.sampler)
        self.uniforms = []
        self.bindings = []
        self.pipelines = []
        for index, textures in enumerate([(self.camera,), (self.horizontal,), (self.camera, self.vertical, self.mask)]):
            ub = self.rhi.newBuffer(G.QRhiBuffer.Type.Dynamic, G.QRhiBuffer.UsageFlag.UniformBuffer, 16)
            ub.create(); self.resources.append(ub); self.uniforms.append(ub)
            bindings = self.rhi.newShaderResourceBindings()
            stage = G.QRhiShaderResourceBinding.StageFlag.FragmentStage
            entries = [G.QRhiShaderResourceBinding.uniformBuffer(0, stage, ub)]
            entries.extend(G.QRhiShaderResourceBinding.sampledTexture(i + 1, stage, t, self.sampler) for i, t in enumerate(textures))
            bindings.setBindings(entries)
            if not bindings.create(): raise RuntimeError('Cannot create shader bindings')
            self.resources.append(bindings); self.bindings.append(bindings)
            pipeline = self.rhi.newGraphicsPipeline()
            vert = G.QShader.fromSerialized(C.QByteArray(shaders['fullscreen.vert'].read_bytes()))
            frag = G.QShader.fromSerialized(C.QByteArray(shaders['compose.frag' if index == 2 else 'blur.frag'].read_bytes()))
            pipeline.setShaderStages([G.QRhiShaderStage(G.QRhiShaderStage.Type.Vertex, vert),
                                      G.QRhiShaderStage(G.QRhiShaderStage.Type.Fragment, frag)])
            pipeline.setTopology(G.QRhiGraphicsPipeline.Topology.Triangles)
            pipeline.setShaderResourceBindings(bindings)
            pipeline.setRenderPassDescriptor(self.targets[index].renderPassDescriptor())
            if not pipeline.create(): raise RuntimeError('Cannot create D3D11 pipeline')
            self.resources.append(pipeline); self.pipelines.append(pipeline)

    def texture(self, size, target=False):
        flags = G.QRhiTexture.Flag.RenderTarget | G.QRhiTexture.Flag.UsedAsTransferSource if target else G.QRhiTexture.Flag(0)
        texture = self.rhi.newTexture(G.QRhiTexture.Format.RGBA8, C.QSize(*size), 1, flags)
        if not texture.create(): raise RuntimeError('Cannot create GPU texture')
        self.resources.append(texture)
        return texture

    def target(self, texture):
        target = self.rhi.newTextureRenderTarget(G.QRhiTextureRenderTargetDescription(G.QRhiColorAttachment(texture)))
        descriptor = target.newCompatibleRenderPassDescriptor()
        target.setRenderPassDescriptor(descriptor)
        if not target.create(): raise RuntimeError('Cannot create render target')
        self.resources.extend([descriptor, target])
        return target

    def render(self, rgba: np.ndarray, mask: np.ndarray, density=.55) -> tuple[np.ndarray, float]:
        width, height = self.size
        self.control.beginFrame()
        cb = self.control.commandBuffer()
        upload = self.rhi.nextResourceUpdateBatch()
        for texture, array in [(self.camera, rgba), (self.mask, mask)]:
            image = G.QImage(array.data, width, height, array.strides[0], G.QImage.Format.Format_RGBA8888)
            upload.uploadTexture(texture, image)
        values = [(1 / width, 0., 5., 0.), (0., 1 / height, 5., 0.), (density, .62, 1.18, 0.)]
        for ub, params in zip(self.uniforms, values):
            upload.updateDynamicBuffer(ub, 0, self.struct.pack('4f', *params))
        for index, target in enumerate(self.targets):
            cb.beginPass(target, G.QColor('black'), G.QRhiDepthStencilClearValue(1, 0), upload if index == 0 else None)
            cb.setGraphicsPipeline(self.pipelines[index])
            cb.setViewport(G.QRhiViewport(0, 0, width, height))
            cb.setShaderResources(self.bindings[index])
            cb.draw(3)
            cb.endPass()
        result = G.QRhiReadbackResult()
        batch = self.rhi.nextResourceUpdateBatch()
        batch.readBackTexture(G.QRhiReadbackDescription(self.output), result)
        cb.resourceUpdate(batch)
        started = time.perf_counter()
        self.control.endFrame()
        self.rhi.finish()
        readback_ms = (time.perf_counter() - started) * 1000
        image = np.frombuffer(bytes(result.data), dtype=np.uint8).reshape(height, width, 4).copy()
        return image, readback_ms

    def close(self):
        for resource in reversed(self.resources):
            resource.destroy()
        self.resources.clear()
        self.control.invalidate()


def run_probe(size: tuple[int, int], duration_s: float, output: Path, vcam=False, shader_dir: Path | None = None) -> dict:
    app = G.QGuiApplication.instance() or G.QGuiApplication([])
    shaders = ({name: shader_dir / (name + '.qsb') for name in ('fullscreen.vert', 'blur.frag', 'compose.frag')}
               if shader_dir else bake(Path(__file__).resolve().parents[1] / '.pytest_cache/fog-probe'))
    renderer = ProbeRenderer(size, shaders)
    width, height = size
    rgba = np.zeros((height, width, 4), dtype=np.uint8)
    rgba[..., 0] = np.arange(width, dtype=np.uint32)[None, :] * 255 // width
    rgba[..., 1] = np.arange(height, dtype=np.uint32)[:, None] * 255 // height
    rgba[..., 3] = 255
    mask = np.full_like(rgba, 255)
    times, reads = [], []
    camera = None
    try:
        clear, _ = renderer.render(rgba, mask, 0.)
        assert np.abs(clear.astype(int) - rgba.astype(int)).max() <= 1, 'GPU output orientation/color mismatch'
        if vcam:
            import pyvirtualcam
            camera = pyvirtualcam.Camera(width=width, height=height, fps=30, fmt=pyvirtualcam.PixelFormat.BGR)
        start = time.perf_counter()
        while time.perf_counter() - start < duration_s:
            before = time.perf_counter()
            image, read = renderer.render(rgba, mask)
            if camera:
                camera.send(np.ascontiguousarray(image[..., 2::-1]))
                camera.sleep_until_next_frame()
            app.processEvents()
            times.append((time.perf_counter() - before) * 1000)
            reads.append(read)
        report = {'size': size, 'backend': renderer.rhi.backendName(), 'frames': len(times),
                  'fps': len(times) / (time.perf_counter() - start), 'vcam': camera.device if camera else None,
                  'frame_ms_p50': statistics.median(times), 'frame_ms_p95': float(np.percentile(times, 95)),
                  'readback_ms_p50': statistics.median(reads), 'readback_ms_p95': float(np.percentile(reads, 95)),
                  'synthetic_input': True, 'orientation_test': 'passed', 'recorded_media': False}
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(json.dumps(report, indent=2), encoding='utf-8')
        return report
    finally:
        if camera: camera.close()
        renderer.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--size', default='1280x720')
    parser.add_argument('--duration', type=float, default=3)
    parser.add_argument('--output', type=Path, default=Path('.pytest_cache/fog-gpu.json'))
    parser.add_argument('--vcam', action='store_true')
    parser.add_argument('--shaders', type=Path)
    args = parser.parse_args()
    print(json.dumps(run_probe(tuple(map(int, args.size.split('x'))), args.duration, args.output, args.vcam, args.shaders), indent=2))

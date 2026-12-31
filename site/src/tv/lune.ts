const poster = new Image();
poster.src = '/acadia.webp';

export function coastline(c: CanvasRenderingContext2D, w: number, h: number, frame?: HTMLVideoElement) {
  const width = frame?.videoWidth || poster.naturalWidth;
  const height = frame?.videoHeight || poster.naturalHeight;
  if (!width || !height || (!frame && !poster.complete)) {
    c.fillStyle = '#071c36';
    c.fillRect(0, 0, w, h);
    return;
  }
  const scale = Math.max(w / width, h / height);
  const dw = width * scale;
  const dh = height * scale;
  c.drawImage(frame ?? poster, (w - dw) / 2, (h - dh) / 2, dw, dh);
}

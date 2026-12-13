type Context = CanvasRenderingContext2D;

const wide = { src: '/lune.webp', lamp: [469, 222], moon: 1622, horizon: 532 };
const square = { src: '/lune-square.webp', lamp: [307, 529], moon: 888, horizon: 855 };
const images = new Map<string, HTMLImageElement>();
const tau = Math.PI * 2;

function beacon(c: Context, t: number) {
  const angle = (t * tau) / 12;
  const length = Math.cos(angle) * 1120;
  const facing = Math.sin(angle);
  const flash = Math.max(0, facing) ** 64;
  c.save();
  c.globalCompositeOperation = 'lighter';
  c.globalAlpha = 0.34 + 0.13 * facing;
  const beam = c.createLinearGradient(0, 0, length, 0);
  beam.addColorStop(0, '#ffb556');
  beam.addColorStop(0.45, '#ffd19555');
  beam.addColorStop(1, '#ffe6ad00');
  c.fillStyle = beam;
  c.beginPath();
  c.moveTo(0, -11);
  c.lineTo(length, 58 * facing - 72);
  c.lineTo(length, 58 * facing + 72);
  c.lineTo(0, 11);
  c.fill();
  c.globalAlpha = 0.4 + flash * 0.6;
  const radius = 90 + flash * 140;
  const glow = c.createRadialGradient(0, 0, 0, 0, 0, radius);
  glow.addColorStop(0, '#fff5c3');
  glow.addColorStop(0.2, '#ffae4c88');
  glow.addColorStop(1, '#ef671900');
  c.fillStyle = glow;
  c.fillRect(-radius, -radius, radius * 2, radius * 2);
  c.restore();
}

// Keep the rocks and breaking surf in front of the simulated surface.
// Cut the two shorelines once, in the coordinates of the original paintings.
const shores = new WeakMap<HTMLImageElement, HTMLCanvasElement>();
function shoreline(image: HTMLImageElement, portrait: boolean) {
  const cached = shores.get(image);
  if (cached) return cached;
  const layer = document.createElement('canvas');
  layer.width = image.naturalWidth;
  layer.height = image.naturalHeight;
  const c = layer.getContext('2d')!;
  c.drawImage(image, 0, 0);
  c.globalCompositeOperation = 'destination-out';
  c.filter = 'blur(7px)';
  const path = portrait
    ? 'M-30 912 L240 895 L452 880 L660 869 L738 857 L1300 857 V1300 H550 L342 1182 L106 1138 L-30 1140Z'
    : 'M-30 623 L210 609 L332 590 L694 576 L899 561 L1130 536 L2210 536 V750 H416 L258 699 L27 669 L-30 677Z';
  c.fill(new Path2D(path));
  shores.set(image, layer);
  return layer;
}

export function coastline(c: Context, w: number, h: number, t: number, water?: HTMLVideoElement) {
  const scene = w / h < 2.04 ? square : wide;
  let image = images.get(scene.src);
  if (!image) {
    image = new Image();
    image.src = scene.src;
    images.set(scene.src, image);
  }
  c.fillStyle = '#071c36';
  c.fillRect(0, 0, w, h);
  const { naturalWidth: width, naturalHeight: height } = image;
  if (!width || !image.complete) return;
  const scale = Math.max(w / width, h / height);
  c.save();
  c.translate((w - width * scale) * 0.5, (h - height * scale) * (scene === square ? 0.41 : 0.53));
  c.scale(scale, scale);
  if (water) {
    // Align the centre of the specular path with the moon in each framing.
    const span = scene === square ? 0.57 : 1;
    const left = Math.max(0, 1434 / 1920 - (scene.moon / width) * span);
    c.drawImage(
      water,
      left * water.videoWidth,
      0,
      span * water.videoWidth,
      water.videoHeight,
      0,
      scene.horizon,
      width,
      height - scene.horizon,
    );
    c.drawImage(shoreline(image, scene === square), 0, 0);
  } else {
    c.drawImage(image, 0, 0);
  }
  const pass = (t % 23) / 1.6;
  if (pass < 1) {
    const x = width * 0.58 - 420 * pass;
    const y = height * 0.08 + 220 * pass;
    const trail = c.createLinearGradient(x, y, x + 150, y - 79);
    trail.addColorStop(0, '#fff');
    trail.addColorStop(1, '#abe0ff00');
    c.globalAlpha = Math.sin(pass * Math.PI);
    c.strokeStyle = trail;
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(x, y);
    c.lineTo(x + 150, y - 79);
    c.stroke();
  }
  c.translate(scene.lamp[0], scene.lamp[1]);
  beacon(c, t);
  c.restore();
}

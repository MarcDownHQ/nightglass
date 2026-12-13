// The static host returns the whole clip even for byte ranges. Give each
// decoder a seekable source, sharing the eight seconds of data across screens.
let source: Promise<string | undefined> | undefined;
async function loadSea() {
  const response = await fetch('/sea.mp4');
  if (response.ok) return URL.createObjectURL(await response.blob());
}

// One media clock per screen. Replays and guests can be at different
// positions, even when two screens are tuned to the same channel.
export class Film {
  private video?: HTMLVideoElement;
  private time = 0;
  private blocked = false;
  private started = false;

  pause() {
    if (this.video && !this.video.paused) this.video.pause();
  }

  // undefined uses the still during startup or on error. null holds the
  // last frame for a seek, including the decoder's seek at the loop point.
  frame(channel: number, time: number): HTMLVideoElement | null | undefined {
    if (channel !== 1) return;
    if (!this.video) {
      const video = document.createElement('video');
      video.loop = true;
      video.muted = true;
      video.playsInline = true;
      video.preload = 'auto';
      source ??= loadSea().catch(() => undefined);
      source.then((url) => {
        if (url) video.src = url;
      });
      this.video = video;
      this.time = time;
    }

    const video = this.video;
    const still = time === this.time;
    const jumped = Math.abs(time - this.time) > 0.5;
    this.time = time;
    if (!Number.isFinite(video.duration) || !video.duration || video.error) return;

    const target = time % video.duration;
    let drift = target - video.currentTime;
    if (drift > video.duration / 2) drift -= video.duration;
    if (drift < -video.duration / 2) drift += video.duration;
    if (still) this.pause();
    // Seek on a change of position. During playback ease out decoder drift
    // without skipping waves or restarting the loop.
    if (!video.seeking) {
      if (still || this.blocked || jumped || video.paused) {
        if (Math.abs(drift) > 0.02) video.currentTime = target;
      } else {
        const rate = Math.abs(drift) < 0.06 ? 1 : drift > 0 ? 1.03 : 0.97;
        if (video.playbackRate !== rate) video.playbackRate = rate;
      }
    }
    if (!still && video.paused && !this.blocked) {
      video.play().catch((error) => {
        if (error.name === 'NotAllowedError' && this.video === video) this.blocked = true;
      });
    }
    if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) return this.started ? null : undefined;
    this.started = true;
    return video;
  }
}

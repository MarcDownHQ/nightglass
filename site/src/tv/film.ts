// One media clock per screen. Replays and guests can be at different
// positions, even when two screens are tuned to the same channel.
export class Film {
  private video?: HTMLVideoElement;
  private time = 0;
  private blocked = false;
  private started = false;
  private lastSeek = -Infinity;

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
      video.src = '/sea.mp4';
      this.video = video;
      this.time = time;
    }

    const video = this.video;
    const still = time === this.time;
    const jumped = Math.abs(time - this.time) > 0.5;
    this.time = time;
    if (!Number.isFinite(video.duration) || !video.duration || video.error) return;

    const target = time % video.duration;
    const difference = Math.abs(video.currentTime - target);
    const drift = Math.min(difference, video.duration - difference);
    if (still) this.pause();
    // On slower decoders a seek can itself take longer than the drift.
    // Wait for playback to settle before correcting the clock again.
    const now = performance.now();
    const precise = still || this.blocked || jumped || video.paused;
    if (!video.seeking && (precise ? drift > 0.02 : drift > 0.22 && now - this.lastSeek > 2500)) {
      video.currentTime = target;
      this.lastSeek = now;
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

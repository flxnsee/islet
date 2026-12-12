import { reducedMotion } from "./motion";
import {
  PARTICLE_STYLES,
  type Particle,
  ParticleField,
  particleAlpha,
  particleX,
} from "./particles";
import type { ParticleKind, ThemeParticles } from "./theme";

/** How long after the last thing that happened the particles stop coming. */
const CALM = 4_000;

/**
 * Draws a theme's particles in the line, behind everything else in it.
 * They stay inside the line because the window region around it decides
 * both what is drawn and what takes clicks.
 *
 * Particles only appear for a while after {@link ParticleView.wake}.
 * When the last ones leave, the frame loop ends. An idle island or
 * one with reduced motion draws nothing.
 */
export class ParticleView {
  private readonly canvas: HTMLCanvasElement;
  private readonly context: CanvasRenderingContext2D | null;
  private readonly darkMode = matchMedia("(prefers-color-scheme: dark)");
  private kind: ParticleKind = "snow";
  private field: ParticleField | null = null;
  private width = 0;
  private height = 0;
  private awakeUntil = 0;
  private lastFrame = 0;
  private running = false;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.context = canvas.getContext("2d");
    this.measure();
    new ResizeObserver(() => this.measure()).observe(canvas);
  }

  /** Changes the particles, or clears the line for `null`. */
  set(particles: ThemeParticles | null): void {
    this.field = null;
    if (particles !== null) {
      this.kind = particles.type;
      this.field = new ParticleField(particles.type, particles.density);
      this.field.setSize(this.width, this.height);
    }
    this.draw();
    this.wake();
  }

  /** Something happened on the island: draw particles for a while. */
  wake(): void {
    if (this.field === null || reducedMotion()) {
      return;
    }
    const now = performance.now();
    this.awakeUntil = now + CALM;
    if (!this.running) {
      this.running = true;
      this.lastFrame = now;
      requestAnimationFrame(this.frame);
    }
  }

  private readonly frame = (now: number): void => {
    const seconds = (now - this.lastFrame) / 1000;
    this.lastFrame = now;
    if (reducedMotion()) {
      // Asked for less motion while particles were moving: clear them at once.
      this.field?.clear();
      this.awakeUntil = 0;
    }
    this.running = this.field?.step(seconds, now < this.awakeUntil) ?? false;
    this.draw();
    if (this.running) {
      requestAnimationFrame(this.frame);
    }
  };

  private measure(): void {
    this.width = this.canvas.clientWidth;
    this.height = this.canvas.clientHeight;
    this.field?.setSize(this.width, this.height);
  }

  private draw(): void {
    const { canvas, context, width, height } = this;
    if (context === null) {
      return;
    }
    // Sizing the canvas here, not whenever the line changes, keeps an idle
    // one untouched.
    const scale = devicePixelRatio;
    const pixelWidth = Math.round(width * scale);
    const pixelHeight = Math.round(height * scale);
    if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
      canvas.width = pixelWidth;
      canvas.height = pixelHeight;
    }
    context.setTransform(scale, 0, 0, scale, 0, 0);
    context.clearRect(0, 0, width, height);
    const style = PARTICLE_STYLES[this.kind];
    const tones = this.darkMode.matches ? style.dark : style.light;
    for (const particle of this.field?.particles ?? []) {
      const alpha = particleAlpha(particle, height);
      if (alpha <= 0) {
        continue;
      }
      context.globalAlpha = alpha;
      context.fillStyle = tones[particle.tone];
      context.save();
      context.translate(particleX(particle), particle.y);
      context.rotate(particle.angle);
      context.beginPath();
      trace(context, this.kind, particle);
      context.fill();
      context.restore();
    }
    context.globalAlpha = 1;
  }
}

/** Traces the outline of `particle` around the origin. */
function trace(context: CanvasRenderingContext2D, kind: ParticleKind, particle: Particle): void {
  const { size, phase, age } = particle;
  // Flat things tumble: they turn their edge towards you and back.
  const tumble = (thinnest: number, speed: number): void => {
    const turned = Math.abs(Math.cos(phase + age * speed));
    context.scale(1, thinnest + (1 - thinnest) * turned);
  };
  switch (kind) {
    case "snow":
      context.arc(0, 0, size, 0, Math.PI * 2);
      break;
    case "embers":
      // A tiny spark that brightens and dims as it drifts.
      context.globalAlpha *= 0.8 + 0.2 * Math.sin(phase + age * 5);
      context.moveTo(0, -size * 1.4);
      context.lineTo(size * 0.75, 0);
      context.lineTo(0, size * 1.4);
      context.lineTo(-size * 0.75, 0);
      context.closePath();
      break;
    case "confetti":
      tumble(0.25, 3);
      context.roundRect(-size * 0.6, -size, size * 1.2, size * 2, 0.6);
      break;
    case "petals":
      tumble(0.6, 1);
      context.moveTo(-size, 0);
      context.bezierCurveTo(-size * 0.5, -size * 1.05, size * 0.9, -size * 0.8, size, 0);
      context.bezierCurveTo(size * 0.9, size * 0.8, -size * 0.5, size * 1.05, -size, 0);
      break;
    case "leaves":
      tumble(0.55, 1.3);
      context.moveTo(-size * 1.2, 0);
      context.quadraticCurveTo(0, -size * 1.1, size * 1.2, 0);
      context.quadraticCurveTo(0, size * 1.1, -size * 1.2, 0);
      break;
  }
}

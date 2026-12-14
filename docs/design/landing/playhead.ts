/**
 * Where the film is. Scrolling moves it through a scene, but one scene turns
 * into the next in its own time: once it has started it plays to the end, so
 * wherever you stop, you never see half a word or half a wipe.
 */
import { TURNS, type Turning } from "./film";

/** How fast it catches up with the scrolling within a scene, per second. */
const CATCH_UP = 6.5;
/** How far into a turn scrolling down sets it off, and scrolling up takes it back. */
const THERE = 0.2;
const BACK = 0.75;
/** How far you scroll the other way before it counts, so a shaky finger does not. */
const SLACK = 0.03;

export class Playhead {
  /** The place in the film now. */
  at: number;
  /** The place it is on its way to. Never in the middle of a turn. */
  rest: number;
  private down = true;
  /** The furthest place in the direction of the scrolling. */
  private furthest: number;

  constructor(place: number) {
    this.furthest = place;
    this.rest = this.restFor(place);
    this.at = this.rest;
  }

  /** Moves on by `seconds`, for a page that is scrolled to `place`. */
  step(place: number, seconds: number): void {
    this.rest = this.restFor(place);
    let left = seconds;
    // A long way to go: hurry, instead of playing every turn at full length.
    const hurry = 1 + 2 * Math.max(0, Math.abs(this.rest - this.at) - 1);
    while (left > 0 && this.at !== this.rest) {
      const on = this.rest > this.at;
      const turning = TURNS.find(({ from, to }) => (on ? this.at >= from && this.at < to : this.at > from && this.at <= to));
      left = turning === undefined ? this.follow(left, on) : this.play(turning, left, on, hurry);
    }
  }

  private restFor(place: number): number {
    if (this.down ? place < this.furthest - SLACK : place > this.furthest + SLACK) {
      this.down = !this.down;
      this.furthest = place;
    } else {
      this.furthest = this.down ? Math.max(place, this.furthest) : Math.min(place, this.furthest);
    }
    const turning = TURNS.find(({ from, to }) => place > from && place < to);
    if (turning === undefined) {
      return place;
    }
    const { from, to } = turning;
    const edge = this.down ? THERE : BACK;
    return (place - from) / (to - from) < edge ? from : to;
  }

  /** Plays a turn at its own speed. Gives back the time that is left over. */
  private play({ from, to, seconds }: Turning, time: number, on: boolean, hurry: number): number {
    const speed = ((to - from) / seconds) * hurry;
    const end = on ? to : from;
    const needs = Math.abs(end - this.at) / speed;
    if (needs <= time) {
      this.at = end;
      return time - needs;
    }
    this.at += (on ? speed : -speed) * time;
    return 0;
  }

  /** Follows the scrolling up to the next turn, or to where it rests. */
  private follow(time: number, on: boolean): number {
    const next = on
      ? Math.min(...TURNS.map(({ from }) => from).filter((from) => from > this.at), this.rest)
      : Math.max(...TURNS.map(({ to }) => to).filter((to) => to < this.at), this.rest);
    const to = this.at + (this.rest - this.at) * (1 - Math.exp(-CATCH_UP * time));
    if (on ? to >= next : to <= next) {
      const part = (next - this.at) / (to - this.at);
      this.at = next;
      return time * (1 - part);
    }
    this.at = Math.abs(this.rest - to) < 0.0004 ? this.rest : to;
    return 0;
  }
}

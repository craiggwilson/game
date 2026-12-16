// The canvas battle scene: sprites, bars, and every combat effect. All
// animation state lives here; the UI feeds it step events and snapshots.
'use strict';

(function () {
  const GAME = (window.GAME = window.GAME || {});

  const SPRITE_DIR = 'assets/sprites/';
  const SPRITE_NAMES = {
    Husk: 'husk', Wisp: 'wisp', Snake: 'snake', Brute: 'brute',
    Gargoyle: 'gargoyle', Reaver: 'reaver', Warden: 'warden', Revenant: 'revenant',
  };
  const TYPE_COLORS = {
    physical: '#e8e4c8', solar: '#e6b450', lunar: '#a98ae0', poison: '#77c85a',
  };
  const CRIT_COLOR = '#ffd75e';
  const SPRITE = 96; // 16px art at 6x, integer-scaled for crisp pixels.

  const images = {};
  function loadSprite(file) {
    if (!images[file]) {
      const img = new Image();
      img.src = SPRITE_DIR + file + '.png';
      images[file] = img;
    }
    return images[file];
  }

  function spriteFor(name) {
    if (name === 'player') return loadSprite('player');
    return loadSprite(SPRITE_NAMES[name] || 'placeholder');
  }

  const rand = (a, b) => a + Math.random() * (b - a);

  class Scene {
    constructor(canvas) {
      this.canvas = canvas;
      this.ctx = canvas.getContext('2d');
      this.tint = document.createElement('canvas');
      this.tint.width = SPRITE;
      this.tint.height = SPRITE;
      this.tintCtx = this.tint.getContext('2d');
      this.tintCtx.imageSmoothingEnabled = false;
      this.units = new Map(); // key: 'player' or enemy id -> visual state
      this.floaters = [];
      this.particles = [];
      this.orbs = [];
      this.shake = 0;
      this.shakeMag = 0;
      this.mist = [];
      this.time = 0;
      this.last = 0;
      this.snapshot = null;
      this.hovered = null;
      // The HUD element kill-essence orbs fly to (set by the UI at boot);
      // its rect is measured in canvas space at each orb's spawn.
      this.orbTargetEl = null;
      this.onOrbArrive = null;
      this.resize();
      this.seedMist();
      canvas.addEventListener('pointermove', (event) => {
        this.hovered = this.hitTest(event.offsetX, event.offsetY);
        canvas.style.cursor = this.hovered && this.hovered.kind === 'enemy' ? 'pointer' : 'default';
      });
      // The action bar wrapping, panels reflowing, or the viewport changing
      // can resize #center without a window-resize event; a ResizeObserver
      // keeps the canvas glued to its container.
      if (typeof ResizeObserver === 'function') {
        this.observer = new ResizeObserver(() => this.resize());
        this.observer.observe(canvas.parentElement);
      }
      requestAnimationFrame((now) => this.frame(now));
    }

    // ===== layout =====

    resize() {
      const rect = this.canvas.parentElement.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      // Track the container exactly. A floor larger than the container makes
      // the canvas overflow #center — and a positioned canvas paints over the
      // static action bar below it, hiding the buttons. Floor (not round) so
      // the canvas can never exceed the container even between reflows.
      const w = Math.max(1, Math.floor(rect.width));
      const h = Math.max(1, Math.floor(rect.height));
      // No-op when nothing moved: writing canvas.width/height resets the 2d
      // state and clears the bitmap, so resize() must stay quiet — render()
      // calls it as a synchronous safety net between reflows.
      if (w === this.w && h === this.h && dpr === this.dpr) return;
      this.w = w;
      this.h = h;
      this.dpr = dpr;
      this.canvas.width = Math.round(this.w * dpr);
      this.canvas.height = Math.round(this.h * dpr);
      this.canvas.style.width = this.w + 'px';
      this.canvas.style.height = this.h + 'px';
      this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      // Setting canvas.width resets the whole 2d state, so the crisp-pixel
      // flag must be re-applied after every resize.
      this.ctx.imageSmoothingEnabled = false;
    }

    seedMist() {
      for (let i = 0; i < 26; i += 1) {
        this.mist.push({ x: rand(0, 1), y: rand(0.35, 0.95), r: rand(20, 70),
          vx: rand(-0.008, 0.008), a: rand(0.02, 0.07) });
      }
    }

    unitX(index, count) {
      const span = this.w * 0.42;
      const start = this.w * 0.5;
      return count <= 1 ? start + span * 0.3 : start + (span * index) / (count - 1);
    }

    groundY() {
      return this.h * 0.72;
    }

    setOrbTarget(element) {
      this.orbTargetEl = element || null;
    }

    // ===== snapshot sync =====

    setSnapshot(snapshot) {
      this.snapshot = snapshot;
      const battle = snapshot.battle;
      if (!battle) {
        // A non-battle phase still shows the player idling on the stage —
        // and in manage, the NEXT battle's formation: the wave preview is the
        // same deterministic generation the fight starts with, so the stage
        // shows dimmed preview units until battle start replaces them.
        if (!this.units.has('player')) this.spawnUnit('player', 'player', this.w * 0.16);
        const preview = snapshot.wavePreview || [];
        preview.forEach((foe, index) => {
          const key = `preview-${index}`;
          if (!this.units.has(key)) {
            const unit = this.spawnUnit(key, foe.name, this.unitX(index, preview.length));
            unit.preview = true;
            unit.alpha = 0.55;
          }
        });
        return;
      }
      if (!this.units.has('player')) {
        this.spawnUnit('player', 'player', this.w * 0.16);
      }
      battle.enemies.forEach((enemy, index) => {
        if (!this.units.has(enemy.id)) {
          this.spawnUnit(enemy.id, enemy.name, this.unitX(index, battle.enemies.length));
        }
      });
    }

    spawnUnit(key, name, x) {
      this.units.set(key, {
        key, name, x, y: this.groundY(),
        bobPhase: rand(0, Math.PI * 2),
        // The player faces the enemies (right, arc 0 rad); foes face back
        // (left, arc π rad) so their shield shimmer faces the incoming blow.
        facing: name === 'player' ? 0 : Math.PI,
        lunge: null, flash: 0, knock: 0, stun: 0, poisonT: 0, shimmer: 0,
        dead: false, fall: 0, preview: false, alpha: 1,
      });
      return this.units.get(key);
    }

    clearUnits() {
      this.units.clear();
      this.floaters.length = 0;
      this.particles.length = 0;
      this.orbs.length = 0;
    }

    // ===== event feeding =====

    unitByName(name) {
      for (const unit of this.units.values()) {
        if (unit.name === name) return unit;
      }
      return null;
    }

    feed(event) {
      if (!event) return;
      // Two event shapes reach the scene: the engine's contract events
      // ({type, …payload flat}) and the mock's ({kind, …payload nested}).
      // Normalize here so both paths animate identically.
      const type = event.type || event.kind;
      const payload = (name) => (event.type ? event : event[name]);
      if (type === 'strike') this.strike(payload('strike'));
      else if (type === 'dodge') this.dodge(payload('dodge'));
      else if (type === 'stun') this.stun(payload('stun'));
      else if (type === 'poison') this.poisonApplied(event);
      // The engine reports item-applied poison as an itemTrigger effect.
      else if (type === 'itemTrigger' && event.kind && event.kind.kind === 'applyPoison') {
        this.poisonApplied(event);
      } else if ((type === 'autoDrink' || type === 'queuedDrink') && event.restored > 0) {
        const player = this.unitByName('player');
        if (player) this.floater(player, `+${event.restored}`, '#8fce74', 18, false);
      }
    }

    strike(strike) {
      if (!strike) return;
      const attacker = this.unitByName(strike.source);
      const target = this.unitByName(strike.target);
      const dir = attacker && target ? Math.sign(target.x - attacker.x) || 1 : 1;
      if (attacker) attacker.lunge = { dir, t: 0 };
      const health = strike.damage ? strike.damage.health : 0;
      const shield = strike.damage ? strike.damage.shield : 0;
      if (target) {
        if (health > 0 || shield > 0) {
          target.flash = 1;
          target.knock = dir * 10;
          this.shake = 0.22;
          this.shakeMag = (strike.crit ? 9 : 3) + Math.min(6, health * 0.4);
          const total = health + shield;
          this.floater(target, `-${total}`, strike.crit ? CRIT_COLOR : (TYPE_COLORS[strike.damageType] || '#e8e4c8'),
            strike.crit ? 30 : 20, strike.crit);
          if (strike.crit) this.burstStars(target.x, target.y - SPRITE * 0.7);
        }
        if (shield > 0) target.shimmer = 1;
        if (strike.damageType === 'poison') {
          target.poisonT = 1;
          this.bubbles(target);
        }
      }
      // A strike that empties health kills: dissolve + essence orbs.
      const snap = this.snapshot && this.snapshot.battle;
      if (target && snap) {
        const combatant = strike.target === 'player' ? snap.player :
          snap.enemies.find((enemy) => enemy.name === strike.target);
        if (combatant && combatant.health.current <= 0 && !target.dead) {
          this.kill(target, combatant.essence || null);
        }
      }
    }

    dodge(dodge) {
      if (!dodge) return;
      const victim = this.unitByName(dodge.victim);
      if (victim) {
        victim.knock = (Math.random() < 0.5 ? -1 : 1) * 6;
        this.floater(victim, 'DODGE', '#9ab4d0', 18, false);
      }
    }

    stun(stun) {
      if (!stun) return;
      const target = this.unitByName(stun.target);
      if (target) target.stun = 1.4;
    }

    poisonApplied(event) {
      const target = this.unitByName(event.target);
      if (target) {
        target.poisonT = 1.6;
        this.bubbles(target);
        this.floater(target, 'POISONED', TYPE_COLORS.poison, 16, false);
      }
    }

    kill(unit, essence) {
      // The moment of defeat: a particle burst, then the unit falls over and
      // REMAINS as a dimmed, desaturated hulk until the battle ends (the
      // hulk says "it was here" even after its stats are gone).
      unit.dead = true;
      unit.fall = 0;
      this.shake = 0.3;
      this.shakeMag = 8;
      for (let i = 0; i < 26; i += 1) {
        this.particles.push({
          x: unit.x + rand(-SPRITE / 2, SPRITE / 2),
          y: unit.y - rand(0, SPRITE),
          vx: rand(-40, 40), vy: rand(-90, -10),
          life: rand(0.5, 1.1), t: 0,
          color: unit.name === 'player' ? '#77c882' : '#c05050',
          size: rand(2, 5),
        });
      }
      if (essence) {
        // Deterministic per kill: one orb per essence point, evenly staggered,
        // all flying to the HUD's essence counter.
        let index = 0;
        for (let i = 0; i < essence.solar; i += 1) this.orb(unit, '#e6b450', index += 1);
        for (let i = 0; i < essence.lunar; i += 1) this.orb(unit, '#a98ae0', index += 1);
      }
    }

    // The orb target is the REAL #hud-essence element, measured in canvas
    // coordinates at spawn — the HUD wraps, so a fixed corner would drift.
    orbTarget() {
      if (!this.orbTargetEl) return { x: 40, y: 24 };
      const elRect = this.orbTargetEl.getBoundingClientRect();
      const cvRect = this.canvas.getBoundingClientRect();
      if (elRect.width === 0 || elRect.height === 0) return { x: 40, y: 24 };
      return {
        x: elRect.left + elRect.width / 2 - cvRect.left,
        y: elRect.top + elRect.height / 2 - cvRect.top,
      };
    }

    orb(unit, color, index) {
      const target = this.orbTarget();
      this.orbs.push({
        x: unit.x + ((index % 3) - 1) * 14,
        y: unit.y - SPRITE / 2 + ((index * 7) % 13) - 6,
        tx: target.x, ty: target.y,
        t: 0, delay: index * 0.06, color,
      });
    }

    floater(unit, text, color, size, crit) {
      this.floaters.push({
        x: unit.x + rand(-10, 10), y: unit.y - SPRITE - rand(0, 14),
        text, color, size, crit, t: 0, life: crit ? 1.2 : 0.95,
      });
    }

    burstStars(x, y) {
      for (let i = 0; i < 10; i += 1) {
        const angle = (Math.PI * 2 * i) / 10;
        this.particles.push({
          x, y, vx: Math.cos(angle) * rand(60, 130), vy: Math.sin(angle) * rand(60, 130),
          life: 0.5, t: 0, color: CRIT_COLOR, size: 3, star: true,
        });
      }
    }

    bubbles(unit) {
      for (let i = 0; i < 6; i += 1) {
        this.particles.push({
          x: unit.x + rand(-20, 20), y: unit.y - rand(10, SPRITE),
          vx: rand(-8, 8), vy: rand(-40, -16),
          life: rand(0.6, 1.2), t: 0, color: TYPE_COLORS.poison, size: rand(2, 4), bubble: true,
        });
      }
    }

    // ===== hit testing (designation) =====

    hitTest(px, py) {
      if (!this.snapshot || !this.snapshot.battle) return null;
      for (const enemy of this.snapshot.battle.enemies) {
        if (enemy.health.current <= 0) continue;
        const unit = this.units.get(enemy.id);
        if (!unit) continue;
        if (px >= unit.x - SPRITE / 2 && px <= unit.x + SPRITE / 2 &&
            py >= unit.y - SPRITE && py <= unit.y + 8) {
          return { kind: 'enemy', id: enemy.id, name: enemy.name };
        }
      }
      return null;
    }

    // ===== frame loop =====

    frame(now) {
      const dt = Math.min(0.05, (now - this.last) / 1000 || 0.016);
      this.last = now;
      this.time += dt;
      this.update(dt);
      this.draw();
      requestAnimationFrame((next) => this.frame(next));
    }

    update(dt) {
      for (const unit of this.units.values()) {
        if (unit.lunge) {
          unit.lunge.t += dt * 6;
          if (unit.lunge.t >= 1) unit.lunge = null;
        }
        unit.flash = Math.max(0, unit.flash - dt * 4);
        unit.knock *= Math.pow(0.001, dt);
        if (Math.abs(unit.knock) < 0.3) unit.knock = 0;
        unit.stun = Math.max(0, unit.stun - dt);
        unit.poisonT = Math.max(0, unit.poisonT - dt * 0.8);
        unit.shimmer = Math.max(0, unit.shimmer - dt * 2.2);
        if (unit.dead && unit.fall < 1) {
          // The defeat fall: rotate toward the ground around the unit's base.
          unit.fall = Math.min(1, unit.fall + dt * 2.2);
        }
      }
      this.floaters = this.floaters.filter((f) => {
        f.t += dt;
        f.y -= dt * 46;
        return f.t < f.life;
      });
      this.particles = this.particles.filter((p) => {
        p.t += dt;
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        if (!p.bubble) p.vy += 160 * dt;
        return p.t < p.life;
      });
      this.orbs = this.orbs.filter((orb) => {
        if (orb.delay > 0) {
          orb.delay -= dt;
          return true;
        }
        orb.t += dt * 1.8;
        if (orb.t >= 1) {
          // The orb reaches the HUD counter: a tiny flare plus the counter's
          // pulse, so every kill's essence reads the same way.
          for (let i = 0; i < 3; i += 1) {
            this.particles.push({ x: orb.tx, y: orb.ty, vx: rand(-30, 30), vy: rand(-30, 30),
              life: 0.3, t: 0, color: orb.color, size: 2 });
          }
          if (this.onOrbArrive) this.onOrbArrive();
          return false;
        }
        return true;
      });
      this.shake = Math.max(0, this.shake - dt);
      for (const mote of this.mist) {
        mote.x += mote.vx * dt;
        if (mote.x < -0.1) mote.x = 1.1;
        if (mote.x > 1.1) mote.x = -0.1;
      }
    }

    drawSprite(unit, img) {
      const ctx = this.ctx;
      if (unit.dead) {
        this.drawCorpse(unit, img);
        return;
      }
      const bob = Math.sin(this.time * 2.2 + unit.bobPhase) * 3;
      let lungeX = 0;
      if (unit.lunge) lungeX = unit.lunge.dir * 34 * Math.sin(Math.PI * Math.min(1, unit.lunge.t));
      const x = unit.x + unit.knock + lungeX;
      const y = unit.y + bob;
      ctx.save();
      ctx.globalAlpha = unit.alpha;
      if (unit.flash > 0) {
        // Tint the sprite toward white for the hit flash without reading
        // pixels back (getImageData would taint a file:// canvas).
        const tc = this.tintCtx;
        tc.clearRect(0, 0, SPRITE, SPRITE);
        tc.drawImage(img, 0, 0, SPRITE, SPRITE);
        tc.globalCompositeOperation = 'source-atop';
        tc.globalAlpha = unit.flash * 0.85;
        tc.fillStyle = '#ffffff';
        tc.fillRect(0, 0, SPRITE, SPRITE);
        tc.globalCompositeOperation = 'source-over';
        tc.globalAlpha = 1;
        ctx.drawImage(this.tint, x - SPRITE / 2, y - SPRITE);
      } else {
        // 5-arg form: the 3-arg form would draw the 16px source at its
        // natural size instead of scaling up to SPRITE.
        ctx.drawImage(img, x - SPRITE / 2, y - SPRITE, SPRITE, SPRITE);
      }
      ctx.restore();
      // Stun stars orbit the head.
      if (unit.stun > 0) {
        ctx.save();
        ctx.fillStyle = '#ffd75e';
        for (let i = 0; i < 3; i += 1) {
          const angle = this.time * 5 + (Math.PI * 2 * i) / 3;
          const sx = x + Math.cos(angle) * 16;
          const sy = y - SPRITE - 8 + Math.sin(angle) * 5;
          ctx.fillRect(sx - 2, sy - 2, 4, 4);
        }
        ctx.restore();
      }
      // Poison tint pulse.
      if (unit.poisonT > 0) {
        ctx.save();
        ctx.globalAlpha = 0.18 * Math.min(1, unit.poisonT) * (0.6 + 0.4 * Math.sin(this.time * 6));
        ctx.fillStyle = TYPE_COLORS.poison;
        ctx.fillRect(x - SPRITE / 2, y - SPRITE, SPRITE, SPRITE);
        ctx.restore();
      }
      // Shield shimmer arc on the struck side: it faces the unit's own
      // facing, so foes (right side of the stage) shield toward the player.
      if (unit.shimmer > 0) {
        ctx.save();
        ctx.globalAlpha = unit.shimmer * 0.7;
        ctx.strokeStyle = '#9ad8e8';
        ctx.lineWidth = 3;
        ctx.beginPath();
        const facing = unit.facing || 0;
        ctx.arc(x, y - SPRITE / 2, SPRITE * 0.62, facing - 0.9, facing + 0.9);
        ctx.stroke();
        ctx.restore();
      }
    }

    // The defeated hulk: the unit falls over around its base (foes fall away
    // from the player, the player toward the stage's left), then remains as
    // a dimmed, desaturated husk with a ground stain — present, but plainly
    // spent, until the next battle's clearUnits.
    drawCorpse(unit, img) {
      const ctx = this.ctx;
      const ease = 1 - Math.pow(1 - unit.fall, 2);
      const dir = unit.name === 'player' ? -1 : 1;
      // Desaturate through the tint canvas with a 'saturation' composite —
      // no pixel readback, so a file:// canvas never taints.
      const tc = this.tintCtx;
      tc.clearRect(0, 0, SPRITE, SPRITE);
      tc.drawImage(img, 0, 0, SPRITE, SPRITE);
      tc.globalCompositeOperation = 'saturation';
      tc.fillStyle = '#808080';
      tc.fillRect(0, 0, SPRITE, SPRITE);
      tc.globalCompositeOperation = 'source-over';
      ctx.save();
      ctx.globalAlpha = 1 - 0.67 * ease; // settles at ~33%
      ctx.translate(unit.x, unit.y + 4 * ease);
      ctx.rotate(dir * (Math.PI / 2) * ease);
      ctx.drawImage(this.tint, -SPRITE / 2, -SPRITE);
      ctx.restore();
    }

    drawBar(unit, combatant) {
      if (!combatant || unit.dead) return;
      const ctx = this.ctx;
      const width = 76;
      const x = unit.x - width / 2;
      const y = unit.y - SPRITE - 16;
      const fraction = Math.max(0, combatant.health.current / combatant.health.max);
      ctx.save();
      ctx.fillStyle = 'rgba(8,8,12,0.75)';
      ctx.fillRect(x - 1, y - 1, width + 2, 7);
      ctx.fillStyle = unit.name === 'player' ? '#4caf5e' : '#c05050';
      ctx.fillRect(x, y, width * fraction, 5);
      // Shield pips under the health bar.
      const shields = [
        { value: combatant.physicalShield, color: '#6699e0' },
        { value: combatant.magicalShield, color: '#a98ae0' },
      ];
      shields.forEach((shield, index) => {
        const sy = y + 8 + index * 5;
        ctx.fillStyle = 'rgba(8,8,12,0.75)';
        ctx.fillRect(x - 1, sy - 1, width + 2, 5);
        ctx.fillStyle = shield.color;
        ctx.fillRect(x, sy, width * Math.max(0, shield.value.current / shield.value.max), 3);
      });
      ctx.restore();
    }

    draw() {
      const ctx = this.ctx;
      const w = this.w;
      const h = this.h;
      ctx.save();
      if (this.shake > 0) {
        ctx.translate(rand(-1, 1) * this.shakeMag * this.shake, rand(-1, 1) * this.shakeMag * this.shake);
      }
      // Background: layered gradients keyed to the sprite palette.
      const sky = ctx.createLinearGradient(0, 0, 0, h);
      sky.addColorStop(0, '#141019');
      sky.addColorStop(0.55, '#1b1620');
      sky.addColorStop(1, '#0d0b10');
      ctx.fillStyle = sky;
      ctx.fillRect(-20, -20, w + 40, h + 40);
      const glow = ctx.createRadialGradient(w * 0.5, h * 0.3, 20, w * 0.5, h * 0.3, w * 0.7);
      glow.addColorStop(0, 'rgba(150,110,200,0.10)');
      glow.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = glow;
      ctx.fillRect(-20, -20, w + 40, h + 40);
      // Drifting mist.
      for (const mote of this.mist) {
        const grad = ctx.createRadialGradient(mote.x * w, mote.y * h, 2, mote.x * w, mote.y * h, mote.r);
        grad.addColorStop(0, `rgba(160,150,190,${mote.a})`);
        grad.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.fillStyle = grad;
        ctx.fillRect(mote.x * w - mote.r, mote.y * h - mote.r, mote.r * 2, mote.r * 2);
      }
      // Ground.
      const ground = this.groundY();
      ctx.fillStyle = '#221c26';
      ctx.fillRect(-20, ground, w + 40, h - ground + 20);
      ctx.fillStyle = 'rgba(230,180,80,0.06)';
      ctx.fillRect(-20, ground, w + 40, 2);

      // Shadows, then sprites. A defeated unit's shadow gives way to a ground
      // stain that grows as it falls.
      const battle = this.snapshot && this.snapshot.battle;
      for (const unit of this.units.values()) {
        if (unit.dead) {
          const dir = unit.name === 'player' ? -1 : 1;
          ctx.save();
          ctx.globalAlpha = 0.28 * unit.fall;
          ctx.fillStyle = '#000000';
          ctx.beginPath();
          ctx.ellipse(unit.x + dir * 22, unit.y + 6, SPRITE * 0.5 * unit.fall, 10, 0, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
          continue;
        }
        ctx.save();
        ctx.globalAlpha = 0.35 * unit.alpha;
        ctx.fillStyle = '#000000';
        ctx.beginPath();
        ctx.ellipse(unit.x, unit.y + 6, SPRITE * 0.36, 8, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }
      for (const unit of this.units.values()) {
        this.drawSprite(unit, spriteFor(unit.name));
      }
      // Designation reticle on the designated enemy.
      if (battle && battle.designated !== null) {
        const unit = this.units.get(battle.designated);
        if (unit && !unit.dead) {
          const pulse = 0.7 + 0.3 * Math.sin(this.time * 6);
          ctx.save();
          ctx.strokeStyle = `rgba(255,215,94,${pulse})`;
          ctx.lineWidth = 2;
          const r = SPRITE * 0.62;
          const cx = unit.x;
          const cy = unit.y - SPRITE / 2;
          for (let i = 0; i < 4; i += 1) {
            const ax = i % 2 === 0 ? -1 : 1;
            const ay = i < 2 ? -1 : 1;
            ctx.beginPath();
            ctx.moveTo(cx + ax * r, cy + ay * r * 0.6 + ay * 8);
            ctx.lineTo(cx + ax * r, cy + ay * r * 0.6);
            ctx.lineTo(cx + ax * r * 0.6, cy + ay * r * 0.6);
            ctx.stroke();
          }
          ctx.restore();
        }
      }
      // Bars and names over each living combatant.
      if (battle) {
        const playerUnit = this.units.get('player');
        if (playerUnit) {
          this.drawBar(playerUnit, battle.player);
          this.drawName(playerUnit, 'You', '#77c882');
        }
        battle.enemies.forEach((enemy) => {
          const unit = this.units.get(enemy.id);
          if (!unit) return;
          this.drawBar(unit, enemy);
          this.drawName(unit, enemy.name, unit.dead ? '#6a6a72' : '#e6786e');
        });
      } else {
        const playerUnit = this.units.get('player');
        if (playerUnit) this.drawName(playerUnit, 'You', '#77c882');
      }
      // Essence orbs flying to the HUD corner.
      for (const orb of this.orbs) {
        if (orb.delay > 0) continue;
        const ease = orb.t * orb.t * (3 - 2 * orb.t);
        const x = orb.x + (orb.tx - orb.x) * ease;
        const y = orb.y + (orb.ty - orb.y) * ease - Math.sin(orb.t * Math.PI) * 40;
        ctx.save();
        ctx.fillStyle = orb.color;
        ctx.shadowColor = orb.color;
        ctx.shadowBlur = 8;
        ctx.beginPath();
        ctx.arc(x, y, 4, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }
      // Particles.
      for (const p of this.particles) {
        ctx.save();
        ctx.globalAlpha = 1 - p.t / p.life;
        ctx.fillStyle = p.color;
        if (p.star) {
          ctx.translate(p.x, p.y);
          ctx.rotate(p.t * 8);
          ctx.fillRect(-p.size, -1, p.size * 2, 2);
          ctx.fillRect(-1, -p.size, 2, p.size * 2);
        } else {
          ctx.beginPath();
          ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
          ctx.fill();
        }
        ctx.restore();
      }
      // Floating text.
      for (const f of this.floaters) {
        const fade = 1 - Math.max(0, f.t / f.life - 0.6) / 0.4;
        ctx.save();
        ctx.globalAlpha = fade;
        ctx.font = `bold ${f.size}px "Courier New", monospace`;
        ctx.textAlign = 'center';
        ctx.lineWidth = 4;
        ctx.strokeStyle = 'rgba(0,0,0,0.8)';
        ctx.strokeText(f.text, f.x, f.y);
        ctx.fillStyle = f.color;
        ctx.fillText(f.text, f.x, f.y);
        if (f.crit) {
          ctx.font = `bold ${Math.round(f.size * 0.5)}px "Courier New", monospace`;
          ctx.fillStyle = CRIT_COLOR;
          ctx.strokeText('CRIT!', f.x, f.y - f.size);
          ctx.fillText('CRIT!', f.x, f.y - f.size);
        }
        ctx.restore();
      }
      ctx.restore();
      // Vignette (outside the shake transform so it frames the panel).
      const vig = ctx.createRadialGradient(w / 2, h / 2, h * 0.35, w / 2, h / 2, h * 0.85);
      vig.addColorStop(0, 'rgba(0,0,0,0)');
      vig.addColorStop(1, 'rgba(0,0,0,0.55)');
      ctx.fillStyle = vig;
      ctx.fillRect(0, 0, w, h);
    }

    drawName(unit, text, color) {
      const ctx = this.ctx;
      ctx.save();
      ctx.font = 'bold 12px "Courier New", monospace';
      ctx.textAlign = 'center';
      ctx.fillStyle = color;
      ctx.fillText(text, unit.x, unit.y - SPRITE - 22);
      ctx.restore();
    }
  }

  GAME.scene = {
    create(canvas) {
      return new Scene(canvas);
    },
  };
})();
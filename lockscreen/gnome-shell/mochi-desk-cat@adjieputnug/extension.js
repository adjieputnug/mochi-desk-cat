import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const DEFAULT_ORDER = [
    'white_calico',
    'orange_white',
    'black_calico',
    'white_gray',
    'black_white',
    'black',
];
const VALID_MODELS = new Set([
    'white_calico',
    'orange_white',
    'white_gray',
    'black',
    'orange',
    'black_calico',
    'black_white',
]);
const MUSIC_POSES = ['dance', 'guitar0', 'guitar1', 'guitar2', 'dj', 'synth', 'drum'];
const FIGHT_WORDS = ['POW!', 'BAM!', 'BONK!', 'RUSUH!', 'MEOW!'];
const HURT_WORDS = ['OUCH!', 'ADUH!', 'OWW!'];
const CARE_WORDS = ['CARE!', 'GET WELL!', 'SORRY!', 'OBAT!'];

export default class MochiDeskCatLockscreenExtension extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._assetsDir = GLib.build_filenamev([this.path, 'assets']);
        this._layer = null;
        this._cats = [];
        this._timerId = 0;
        this._simTick = 0;
        this._sessionSigId = 0;

        this._sessionSigId = Main.sessionMode.connect('updated', () => {
            this._syncSessionMode();
        });
        this._syncSessionMode();
    }

    disable() {
        if (this._sessionSigId) {
            Main.sessionMode.disconnect(this._sessionSigId);
            this._sessionSigId = 0;
        }
        this._destroyStage();
        this._settings = null;
    }

    _syncSessionMode() {
        const isLocked = Main.sessionMode.currentMode === 'unlock-dialog';
        if (isLocked) {
            this._buildStage();
        } else {
            this._destroyStage();
        }
    }

    _modelForSlot(idx) {
        const raw = (this._settings.get_string('cat-models') || '').split(',');
        if (idx < raw.length) {
            const candidate = raw[idx].trim();
            if (VALID_MODELS.has(candidate)) {
                return candidate;
            }
        }
        return DEFAULT_ORDER[idx % DEFAULT_ORDER.length];
    }

    _frameUri(catId, name) {
        const path = GLib.build_filenamev([this._assetsDir, catId, `${name}.png`]);
        return Gio.File.new_for_path(path).get_uri();
    }

    _overlayUri(name) {
        const path = GLib.build_filenamev([this._assetsDir, `${name}.png`]);
        return Gio.File.new_for_path(path).get_uri();
    }

    _buildStage() {
        if (this._layer) {
            return;
        }
        const monitor = Main.layoutManager.primaryMonitor;
        if (!monitor) {
            return;
        }

        const count = Math.max(1, Math.min(6, this._settings.get_int('cat-count') || 2));
        const scale = Math.max(2, Math.min(6, this._settings.get_int('cat-scale') || 4));
        const stageW = monitor.width;
        const stageH = monitor.height;

        this._layer = new St.Widget({
            reactive: false,
            x: monitor.x,
            y: monitor.y,
            width: stageW,
            height: stageH,
        });

        const initModes = ['keyboard', 'walk', 'popcorn', 'guitar0', 'dance', 'sit'];
        this._cats = [];

        for (let i = 0; i < count; i++) {
            const catId = this._modelForSlot(i);
            const spriteH = 32 * scale + 24;
            const spriteW = 40 * scale;
            const floorY = Math.max(24, stageH - spriteH - 12);
            const span = Math.max(160, stageW - spriteW - 40);
            const startX = count <= 1
                ? Math.max(16, Math.round((stageW - spriteW) * 0.72))
                : Math.round(20 + ((i * span) / Math.max(1, count - 1)) * 0.85);

            const container = new St.Widget({
                reactive: false,
                x: startX,
                y: floorY,
                width: spriteW,
                height: spriteH,
            });
            const sprite = new St.Icon({
                gicon: Gio.icon_new_for_string(GLib.build_filenamev([this._assetsDir, catId, 'sit_0.png'])),
                icon_size: spriteH,
                x: 0,
                y: 0,
                width: spriteW,
                height: spriteH,
                pivot_point: new Clutter.Point({x: 0.5, y: 0.5}),
            });
            const overlay = new St.Icon({
                icon_size: 32,
                x: Math.round((spriteW - 32) / 2),
                y: -18,
                visible: false,
            });
            const badge = new St.Label({
                text: '',
                style: 'background-color: rgba(34,34,46,0.92); color: #fffcf0; border: 2px solid #ffd646; border-radius: 5px; padding: 2px 6px; font-weight: bold; font-size: 11px; font-family: monospace;',
                visible: false,
            });

            container.add_child(sprite);
            container.add_child(overlay);
            container.add_child(badge);
            this._layer.add_child(container);

            this._cats.push({
                catId,
                scale,
                spriteW,
                spriteH,
                floorY,
                stageW,
                x: startX,
                y: floorY,
                dir: i % 2 === 0 ? 1 : -1,
                mode: initModes[i % initModes.length],
                tick: i * 19,
                stateTicks: 70 + i * 25,
                heartTicks: 0,
                fightCount: 0,
                fightCooldown: 55 + i * 30,
                fightCenterX: startX,
                fightCenterY: floorY,
                fightOpp: -1,
                fightLoser: false,
                caringFor: -1,
                musicIdx: i % MUSIC_POSES.length,
                jumpStartX: startX,
                jumpTargetX: startX,
                jumpStep: 0,
                jumpTotal: 22,
                bubbleTicks: 0,
                lastFrame: '',
                container,
                sprite,
                overlay,
                badge,
            });
        }

        const parent = Main.screenShield?._lockDialogGroup ?? Main.layoutManager.uiGroup;
        parent.add_child(this._layer);

        this._timerId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 45, () => {
            this._step();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _destroyStage() {
        if (this._timerId) {
            GLib.source_remove(this._timerId);
            this._timerId = 0;
        }
        if (this._layer) {
            this._layer.destroy();
            this._layer = null;
        }
        this._cats = [];
    }

    _showBubble(cat, text, ticks) {
        cat.badge.set_text(text);
        cat.badge.set_position(Math.max(0, Math.round((cat.spriteW - 64) / 2)), -22);
        cat.badge.visible = true;
        cat.bubbleTicks = ticks;
    }

    _pickNext(cat) {
        const r = Math.random();
        if (r < 0.24) {
            cat.mode = 'walk';
            cat.dir = Math.random() < 0.5 ? -1 : 1;
            cat.stateTicks = 80 + Math.floor(Math.random() * 85);
        } else if (r < 0.36) {
            cat.mode = 'keyboard';
            cat.stateTicks = 90 + Math.floor(Math.random() * 80);
        } else if (r < 0.48) {
            const dx = (Math.random() < 0.5 ? -1 : 1) * (90 + Math.floor(Math.random() * 120));
            const maxX = Math.max(0, cat.stageW - cat.spriteW);
            cat.jumpStartX = cat.x;
            cat.jumpTargetX = Math.max(0, Math.min(maxX, cat.x + dx));
            cat.dir = cat.jumpTargetX >= cat.jumpStartX ? 1 : -1;
            cat.jumpStep = 0;
            cat.mode = 'jump';
        } else if (r < 0.58) {
            cat.mode = 'popcorn';
            cat.stateTicks = 95 + Math.floor(Math.random() * 70);
        } else if (r < 0.78) {
            cat.musicIdx = (cat.musicIdx + 1 + Math.floor(Math.random() * (MUSIC_POSES.length - 1))) % MUSIC_POSES.length;
            cat.mode = MUSIC_POSES[cat.musicIdx];
            cat.stateTicks = 85 + Math.floor(Math.random() * 75);
        } else if (r < 0.89) {
            cat.mode = 'sleep';
            cat.stateTicks = 90 + Math.floor(Math.random() * 80);
        } else {
            cat.mode = 'sit';
            if (Math.random() < 0.55) {
                cat.heartTicks = 26;
            }
            cat.stateTicks = 60 + Math.floor(Math.random() * 55);
        }
    }

    _activeFrame(cat) {
        const t = cat.tick;
        if (cat.mode === 'keyboard') return `kb_${Math.floor(t / 5) % 4}`;
        if (cat.mode === 'walk') return `walk_${Math.floor(t / 3) % 6}`;
        if (cat.mode === 'jump') {
            const p = cat.jumpStep / Math.max(1, cat.jumpTotal);
            return p < 0.33 ? 'jump_0' : (p < 0.67 ? 'jump_1' : 'jump_2');
        }
        if (cat.mode === 'sleep') return `sleep_${Math.floor(t / 9) % 4}`;
        if (cat.mode === 'popcorn') return `popcorn_${Math.floor(t / 6) % 6}`;
        if (MUSIC_POSES.includes(cat.mode)) return `${cat.mode}_${Math.floor(t / 4) % 4}`;
        if (cat.mode === 'fight') return `fight_${Math.floor(t / 2) % 6}`;
        if (cat.mode === 'injured') return `injured_${Math.floor(t / 2) % 8}`;
        if (cat.mode === 'bed') return `bed_${Math.floor(t / 7) % 4}`;
        if (cat.heartTicks > 0) return 'sit_happy';
        if ((t % 68) < 4) return 'sit_blink';
        return `sit_${Math.floor(t / 9) % 4}`;
    }

    _step() {
        this._simTick += 1;
        const cats = this._cats;
        const n = cats.length;

        for (let i = 0; i < n; i++) {
            const c = cats[i];
            c.tick += 1;
            if (c.heartTicks > 0) c.heartTicks -= 1;
            if (c.fightCooldown > 0) c.fightCooldown -= 1;
            if (c.bubbleTicks > 0) {
                c.bubbleTicks -= 1;
                if (c.bubbleTicks === 0) c.badge.visible = false;
            }

            if (c.mode === 'fight') {
                c.stateTicks -= 1;
                c.x = Math.max(0, Math.min(c.stageW - c.spriteW, c.fightCenterX + (Math.random() - 0.5) * 6));
                c.y = Math.max(24, Math.min(c.floorY, c.fightCenterY + (Math.random() - 0.5) * 4));
                if (c.tick % 14 === 0) {
                    this._showBubble(c, FIGHT_WORDS[Math.floor(Math.random() * FIGHT_WORDS.length)], 14);
                }
                if (c.stateTicks <= 0) {
                    const opp = c.fightOpp;
                    const wasLoser = c.fightLoser;
                    c.fightOpp = -1;
                    c.fightLoser = false;
                    c.fightCooldown = 280 + Math.floor(Math.random() * 140);
                    if (wasLoser) {
                        c.fightCount += 1;
                        if (c.fightCount >= 2) {
                            c.fightCount = 0;
                            c.mode = 'bed';
                            c.stateTicks = 240;
                            c.x = c.fightCenterX;
                            c.y = c.fightCenterY;
                            this._showBubble(c, Math.random() < 0.5 ? 'REST...' : 'SICK...', 60);
                            if (opp >= 0 && opp < n && opp !== i && cats[opp].mode !== 'bed') {
                                cats[opp].caringFor = i;
                                cats[opp].mode = 'walk';
                                this._showBubble(cats[opp], 'CARE!', 45);
                            }
                        } else {
                            c.mode = 'injured';
                            c.stateTicks = 130;
                            this._showBubble(c, HURT_WORDS[Math.floor(Math.random() * HURT_WORDS.length)], 55);
                        }
                    } else if (c.caringFor < 0) {
                        c.mode = 'walk';
                        c.dir = (opp >= 0 && i < opp) ? -1 : 1;
                        c.stateTicks = 75;
                    }
                }
            } else if (c.mode === 'bed') {
                c.stateTicks -= 1;
                if (c.stateTicks <= 0) {
                    this._showBubble(c, Math.random() < 0.5 ? 'SEHAT!' : 'HEALED!', 45);
                    c.heartTicks = 26;
                    c.mode = 'sit';
                    c.stateTicks = 55;
                }
            } else if (c.mode === 'injured') {
                c.stateTicks -= 1;
                if (c.stateTicks <= 0) {
                    c.mode = 'sit';
                    c.stateTicks = 45;
                }
            } else if (c.caringFor >= 0) {
                const patient = c.caringFor < n ? cats[c.caringFor] : null;
                if (!patient || patient.mode !== 'bed') {
                    c.caringFor = -1;
                    c.heartTicks = 24;
                    this._showBubble(c, 'YAY!', 38);
                    c.mode = 'sit';
                    c.stateTicks = 45;
                } else {
                    const sideX = (patient.x + patient.spriteW + 12 + c.spriteW <= c.stageW)
                        ? patient.x + patient.spriteW - 16
                        : Math.max(0, patient.x - c.spriteW + 16);
                    const dx = sideX - c.x;
                    const dy = patient.y - c.y;
                    const step = Math.max(3, c.scale * 0.9);
                    if (Math.abs(dx) <= step && Math.abs(dy) <= step) {
                        c.x = sideX;
                        c.y = patient.y;
                        c.dir = patient.x >= c.x ? 1 : -1;
                        c.mode = 'sit';
                        if (c.tick % 60 === 0) {
                            this._showBubble(c, CARE_WORDS[Math.floor(Math.random() * CARE_WORDS.length)], 40);
                            c.heartTicks = 20;
                        }
                    } else {
                        c.mode = 'walk';
                        c.dir = dx >= 0 ? 1 : -1;
                        c.x += Math.max(-step, Math.min(step, dx));
                        c.y += Math.max(-step, Math.min(step, dy));
                    }
                }
            } else if (c.mode === 'jump') {
                c.jumpStep += 1;
                const p = Math.min(1.0, c.jumpStep / Math.max(1, c.jumpTotal));
                c.x = c.jumpStartX + (c.jumpTargetX - c.jumpStartX) * p;
                c.y = c.floorY - 68 * 4 * p * (1 - p);
                if (p >= 1.0) {
                    c.x = c.jumpTargetX;
                    c.y = c.floorY;
                    c.mode = 'sit';
                    c.stateTicks = 45 + Math.floor(Math.random() * 40);
                }
            } else {
                if (c.mode === 'walk') {
                    const step = Math.max(2.2, c.scale * 0.72);
                    let nx = c.x + c.dir * step;
                    const maxX = Math.max(0, c.stageW - c.spriteW);
                    if (nx <= 0) {
                        nx = 0;
                        c.dir = 1;
                    } else if (nx >= maxX) {
                        nx = maxX;
                        c.dir = -1;
                    }
                    c.x = nx;
                }
                c.y = c.floorY;
                c.stateTicks -= 1;
                if (c.stateTicks <= 0) {
                    this._pickNext(c);
                }
            }

            // Update rendered sprite & overlays
            const frame = this._activeFrame(c);
            if (frame !== c.lastFrame) {
                const filePath = GLib.build_filenamev([this._assetsDir, c.catId, `${frame}.png`]);
                c.sprite.set_gicon(Gio.icon_new_for_string(filePath));
                c.lastFrame = frame;
            }
            const flip = c.dir < 0 && !['keyboard', 'popcorn', 'bed', 'sleep', ...MUSIC_POSES].includes(c.mode);
            c.sprite.scale_x = flip ? -1 : 1;
            c.container.set_position(Math.round(c.x), Math.round(c.y));

            if (c.heartTicks > 0 && c.mode === 'sit') {
                c.overlay.set_gicon(Gio.icon_new_for_string(GLib.build_filenamev([this._assetsDir, 'heart.png'])));
                c.overlay.set_position(Math.round((c.spriteW - 32) / 2), -14 - (26 - c.heartTicks));
                c.overlay.visible = true;
            } else if (c.mode === 'sleep') {
                c.overlay.set_gicon(Gio.icon_new_for_string(GLib.build_filenamev([this._assetsDir, 'zzz.png'])));
                c.overlay.set_position(c.spriteW - 44, -12 - Math.round(Math.abs(Math.sin(c.tick * 0.14)) * 10));
                c.overlay.visible = true;
            } else if (MUSIC_POSES.includes(c.mode)) {
                c.overlay.set_gicon(Gio.icon_new_for_string(GLib.build_filenamev([this._assetsDir, 'note.png'])));
                c.overlay.set_position(
                    Math.round((c.spriteW - 36) / 2 + Math.sin(c.tick * 0.12) * 14),
                    -14 - Math.round(Math.abs(Math.sin(c.tick * 0.18)) * 10),
                );
                c.overlay.visible = true;
            } else {
                c.overlay.visible = false;
            }
        }

        // Multi-cat Tom & Jerry fight collision check
        if (n >= 2) {
            for (let a = 0; a < n; a++) {
                const ca = cats[a];
                if (ca.fightCooldown > 0 || ca.caringFor >= 0) continue;
                if (ca.mode !== 'walk' && ca.mode !== 'sit') continue;
                for (let b = a + 1; b < n; b++) {
                    const cb = cats[b];
                    if (cb.fightCooldown > 0 || cb.caringFor >= 0) continue;
                    if (cb.mode !== 'walk' && cb.mode !== 'sit') continue;
                    if (Math.abs(ca.x - cb.x) < 78 && Math.abs(ca.y - cb.y) < 48) {
                        if (Math.random() < 0.38) {
                            const midX = (ca.x + cb.x) * 0.5;
                            const midY = (ca.y + cb.y) * 0.5;
                            const sep = Math.max(10, ca.spriteW * 0.08);
                            const aLoses = Math.random() < 0.5;
                            const word = FIGHT_WORDS[Math.floor(Math.random() * FIGHT_WORDS.length)];
                            ca.mode = 'fight';
                            ca.stateTicks = 56;
                            ca.fightCenterX = Math.max(0, Math.min(ca.stageW - ca.spriteW, midX - sep));
                            ca.fightCenterY = midY;
                            ca.dir = 1;
                            ca.fightOpp = b;
                            ca.fightLoser = aLoses;
                            this._showBubble(ca, word, 16);

                            cb.mode = 'fight';
                            cb.stateTicks = 56;
                            cb.fightCenterX = Math.max(0, Math.min(cb.stageW - cb.spriteW, midX + sep));
                            cb.fightCenterY = midY;
                            cb.dir = -1;
                            cb.fightOpp = a;
                            cb.fightLoser = !aLoses;
                            this._showBubble(cb, word, 16);
                        } else {
                            ca.fightCooldown = 90;
                            cb.fightCooldown = 90;
                        }
                        break;
                    }
                }
            }
        }
    }
}

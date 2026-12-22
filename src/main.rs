// Nova Arena: оффлайн игра 2 на 2 против ботов (Macroquad 0.4)
// Часть 1 из 3: импорты, константы, типы данных, вспомогательные функции.

#![allow(dead_code)]

use macroquad::prelude::*;

const WORLD_W: f32 = 2400.0;
const WORLD_H: f32 = 1600.0;
const MAX_LEVEL: u32 = 8;
const SKILL_CD: [f32; 4] = [4.0, 8.0, 6.0, 18.0];
const JOY_RADIUS: f32 = 70.0;
const BLUE_NEXUS: usize = 8;
const RED_NEXUS: usize = 9;
const MINION_PERIOD: f32 = 12.0;
const MINIONS_PER_WAVE: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Team {
    Blue,
    Red,
}

impl Team {
    fn other(self) -> Team {
        match self {
            Team::Blue => Team::Red,
            Team::Red => Team::Blue,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Hero,
    Minion,
    Tower,
    Nexus,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum GameState {
    Play,
    Win,
    Lose,
}

// Дорожка: база синих, два промежуточных узла, база красных.
fn lane() -> [Vec2; 5] {
    [
        vec2(150.0, 1450.0),
        vec2(700.0, 1000.0),
        vec2(1200.0, 800.0),
        vec2(1700.0, 600.0),
        vec2(2250.0, 150.0),
    ]
}

fn base_pos(team: Team) -> Vec2 {
    match team {
        Team::Blue => vec2(150.0, 1450.0),
        Team::Red => vec2(2250.0, 150.0),
    }
}

fn tower_positions(team: Team) -> [Vec2; 2] {
    match team {
        Team::Blue => [vec2(600.0, 1160.0), vec2(950.0, 900.0)],
        Team::Red => [vec2(1800.0, 440.0), vec2(1450.0, 700.0)],
    }
}

// Точка появления героя или миньона рядом с базой.
fn spawn_point(team: Team, i: usize) -> Vec2 {
    let dir = match team {
        Team::Blue => vec2(1.0, -1.0),
        Team::Red => vec2(-1.0, 1.0),
    };
    base_pos(team) + dir * (60.0 + 18.0 * i as f32)
}

// Маршрут миньонов и ботов от базы команды к базе противника.
fn route(team: Team) -> Vec<Vec2> {
    let l = lane();
    match team {
        Team::Blue => l[1..].to_vec(),
        Team::Red => l[..4].iter().rev().cloned().collect(),
    }
}

fn xp_need(level: u32) -> u32 {
    100 + 60 * level
}

fn team_color(team: Team) -> Color {
    match team {
        Team::Blue => Color::new(0.25, 0.6, 1.0, 1.0),
        Team::Red => Color::new(1.0, 0.35, 0.3, 1.0),
    }
}

fn fade(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

// Любой боевой юнит: герой, миньон, башня или нексус.
#[derive(Clone)]
struct Unit {
    kind: Kind,
    team: Team,
    pos: Vec2,
    hp: f32,
    max_hp: f32,
    radius: f32,
    dmg: f32,
    range: f32,
    speed: f32,
    atk_period: f32,
    atk_timer: f32,
    route: Vec<Vec2>,
    wp: usize,
    is_player: bool,
    level: u32,
    xp: u32,
    cds: [f32; 4],
    respawn: f32,
    slow: f32,
    home: Vec2,
}

impl Unit {
    fn blank(kind: Kind, team: Team, pos: Vec2) -> Unit {
        Unit {
            kind,
            team,
            pos,
            hp: 1.0,
            max_hp: 1.0,
            radius: 12.0,
            dmg: 0.0,
            range: 0.0,
            speed: 0.0,
            atk_period: 1.0,
            atk_timer: 0.0,
            route: Vec::new(),
            wp: 0,
            is_player: false,
            level: 1,
            xp: 0,
            cds: [0.0; 4],
            respawn: 0.0,
            slow: 0.0,
            home: pos,
        }
    }

    fn hero(team: Team, pos: Vec2, is_player: bool) -> Unit {
        let mut u = Unit::blank(Kind::Hero, team, pos);
        u.hp = 600.0;
        u.max_hp = 600.0;
        u.radius = 22.0;
        u.dmg = 55.0;
        u.range = 210.0;
        u.speed = 170.0;
        u.atk_period = 0.9;
        u.is_player = is_player;
        u
    }

    fn minion(team: Team, pos: Vec2, path: Vec<Vec2>) -> Unit {
        let mut u = Unit::blank(Kind::Minion, team, pos);
        u.hp = 260.0;
        u.max_hp = 260.0;
        u.radius = 12.0;
        u.dmg = 14.0;
        u.range = 110.0;
        u.speed = 70.0;
        u.atk_period = 1.0;
        u.route = path;
        u
    }

    fn tower(team: Team, pos: Vec2) -> Unit {
        let mut u = Unit::blank(Kind::Tower, team, pos);
        u.hp = 1300.0;
        u.max_hp = 1300.0;
        u.radius = 28.0;
        u.dmg = 45.0;
        u.range = 260.0;
        u.atk_period = 1.1;
        u
    }

    fn nexus(team: Team, pos: Vec2) -> Unit {
        let mut u = Unit::blank(Kind::Nexus, team, pos);
        u.hp = 2500.0;
        u.max_hp = 2500.0;
        u.radius = 65.0;
        u
    }
}

// Снаряд: летит по прямой и бьёт первого живого врага, которого задел.
#[derive(Clone, Copy)]
struct Proj {
    pos: Vec2,
    vel: Vec2,
    dmg: f32,
    team: Team,
    owner: usize,
    life: f32,
    radius: f32,
}

// Метеор R: падает с задержкой t и наносит урон по области.
#[derive(Clone, Copy)]
struct Meteor {
    pos: Vec2,
    radius: f32,
    dmg: f32,
    team: Team,
    owner: usize,
    t: f32,
}

// Визуальный эффект: расширяющееся кольцо.
#[derive(Clone, Copy)]
struct Fx {
    pos: Vec2,
    radius: f32,
    color: Color,
    t: f32,
    dur: f32,
}

impl Fx {
    fn ring(pos: Vec2, radius: f32, color: Color, dur: f32) -> Fx {
        Fx {
            pos,
            radius,
            color,
            t: 0.0,
            dur,
        }
    }
}
// ===================== Часть 2 из 3 =====================
// Состояние игры, управление, способности, бой и ИИ героев.

const SKILL_BTN_R: f32 = 48.0;

struct Game {
    units: Vec<Unit>,
    projs: Vec<Proj>,
    meteors: Vec<Meteor>,
    fxs: Vec<Fx>,
    spawn_timer: f32,
    time: f32,
    kills: u32,
    deaths: u32,
    state: GameState,
    joy_id: Option<u64>,
    joy_origin: Vec2,
    joy_pos: Vec2,
    face: Vec2,
}

// Масштаб интерфейса в зависимости от высоты экрана.
fn ui_scale(sh: f32) -> f32 {
    (sh / 720.0).clamp(0.8, 2.0)
}

fn skill_radius(sh: f32) -> f32 {
    SKILL_BTN_R * ui_scale(sh)
}

// Центры кнопок способностей: Q, W сверху; E, R снизу (правый нижний угол).
fn skill_centers(sw: f32, sh: f32) -> [Vec2; 4] {
    let s = ui_scale(sh);
    let x1 = sw - 260.0 * s;
    let x2 = sw - 140.0 * s;
    let y1 = sh - 220.0 * s;
    let y2 = sh - 100.0 * s;
    [vec2(x1, y1), vec2(x2, y1), vec2(x1, y2), vec2(x2, y2)]
}

impl Game {
    fn new() -> Game {
        let mut units = Vec::new();

        // Герои: 0 — игрок, 1 — союзный бот (Blue); 2, 3 — боты врага (Red).
        let heroes = [
            (Team::Blue, 0usize, true),
            (Team::Blue, 1usize, false),
            (Team::Red, 0usize, false),
            (Team::Red, 1usize, false),
        ];
        for (team, i, is_player) in heroes {
            let mut h = Unit::hero(team, spawn_point(team, i), is_player);
            h.route = route(team);
            units.push(h);
        }

        // Башни: синие 4 и 5, красные 6 и 7.
        for team in [Team::Blue, Team::Red] {
            for pos in tower_positions(team) {
                units.push(Unit::tower(team, pos));
            }
        }

        // Нексусы: синий 8, красный 9.
        units.push(Unit::nexus(Team::Blue, base_pos(Team::Blue)));
        units.push(Unit::nexus(Team::Red, base_pos(Team::Red)));

        Game {
            units,
            projs: Vec::new(),
            meteors: Vec::new(),
            fxs: Vec::new(),
            spawn_timer: 2.0,
            time: 0.0,
            kills: 0,
            deaths: 0,
            state: GameState::Play,
            joy_id: None,
            joy_origin: vec2(0.0, 0.0),
            joy_pos: vec2(0.0, 0.0),
            face: (base_pos(Team::Red) - base_pos(Team::Blue)).normalize(),
        }
    }

    // Направление движения игрока: клавиатура или джойстик, длина не больше 1.
    fn move_input(&self) -> Vec2 {
        let mut d = vec2(0.0, 0.0);
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
            d.x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
            d.x += 1.0;
        }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            d.y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            d.y += 1.0;
        }

        if self.joy_id.is_some() {
            let radius = JOY_RADIUS * ui_scale(screen_height());
            let off = (self.joy_pos - self.joy_origin) / radius;
            d = if off.length() > 1.0 { off.normalize() } else { off };
        }

        if d.length() > 1.0 {
            d = d.normalize();
        }
        d
    }

    // Сенсорный ввод: джойстик в левой половине, кнопки способностей справа.
    fn handle_touch(&mut self) {
        let sw = screen_width();
        let sh = screen_height();
        let centers = skill_centers(sw, sh);
        let br = skill_radius(sh);

        for t in touches() {
            match t.phase {
                TouchPhase::Started => {
                    let mut used = false;
                    for (slot, c) in centers.iter().enumerate() {
                        if t.position.distance(*c) <= br {
                            self.cast_player(slot);
                            used = true;
                            break;
                        }
                    }
                    if !used && t.position.x < sw * 0.5 && self.joy_id.is_none() {
                        self.joy_id = Some(t.id);
                        self.joy_origin = t.position;
                        self.joy_pos = t.position;
                    }
                }
                TouchPhase::Moved | TouchPhase::Stationary => {
                    if self.joy_id == Some(t.id) {
                        self.joy_pos = t.position;
                    }
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    if self.joy_id == Some(t.id) {
                        self.joy_id = None;
                    }
                }
            }
        }
    }

    // Способность игрока: цель — перед героем, по направлению взгляда.
    fn cast_player(&mut self, slot: usize) {
        let aim = self.units[0].pos + self.face * 260.0;
        self.cast(0, slot, aim);
    }

    // Применение способности slot (0..4) героем ui в точку aim.
    fn cast(&mut self, ui: usize, slot: usize, aim: Vec2) {
        let (alive, ready, team, pos, lvl) = {
            let u = &self.units[ui];
            (u.hp > 0.0, u.cds[slot] <= 0.0, u.team, u.pos, u.level)
        };
        if !alive || !ready {
            return;
        }
        self.units[ui].cds[slot] = SKILL_CD[slot];

        let dir = (aim - pos).normalize_or_zero();
        let dir = if dir.length_squared() < 0.0001 { self.face } else { dir };
        let lv = lvl as f32;

        match slot {
            0 => {
                // Q: снаряд, летит по прямой.
                self.projs.push(Proj {
                    pos,
                    vel: dir * 700.0,
                    dmg: 90.0 + 12.0 * lv,
                    team,
                    owner: ui,
                    life: 1.2,
                    radius: 14.0,
                });
            }
            1 => {
                // W: взрыв вокруг героя с замедлением.
                self.area_damage(pos, 170.0, 70.0 + 10.0 * lv, team, ui, 1.5);
            }
            2 => {
                // E: рывок вперёд на 200 px в пределах карты.
                let np = pos + dir * 200.0;
                let u = &mut self.units[ui];
                u.pos = vec2(np.x.clamp(0.0, WORLD_W), np.y.clamp(0.0, WORLD_H));
            }
            3 => {
                // R: метеор падает в точку aim с задержкой 0.9 с.
                self.meteors.push(Meteor {
                    pos: aim,
                    radius: 150.0,
                    dmg: 220.0 + 20.0 * lv,
                    team,
                    owner: ui,
                    t: 0.9,
                });
                self.fxs.push(Fx::ring(aim, 150.0, fade(team_color(team), 0.5), 0.9));
            }
            _ => {}
        }
    }

    // Урон по области всем живым врагам внутри радиуса.
    fn area_damage(&mut self, pos: Vec2, radius: f32, dmg: f32, team: Team, owner: usize, slow: f32) {
        let mut targets = Vec::new();
        for (i, u) in self.units.iter().enumerate() {
            if u.team != team && u.hp > 0.0 && u.pos.distance(pos) < radius + u.radius {
                targets.push(i);
            }
        }
        for ti in targets {
            let kind = self.units[ti].kind;
            if slow > 0.0 && kind != Kind::Tower && kind != Kind::Nexus {
                self.units[ti].slow = slow;
            }
            self.damage(ti, dmg, Some(owner));
        }
        self.fxs.push(Fx::ring(pos, radius, fade(team_color(team), 0.8), 0.35));
    }

    // Нанесение урона юниту ti. При смерти: респаун героя, награды, счёт.
    fn damage(&mut self, ti: usize, amount: f32, killer: Option<usize>) {
        if self.units[ti].hp <= 0.0 {
            return;
        }
        self.units[ti].hp -= amount;
        if self.units[ti].hp > 0.0 {
            return;
        }
        self.units[ti].hp = 0.0;

        let kind = self.units[ti].kind;
        let is_player = self.units[ti].is_player;
        let level = self.units[ti].level;
        let pos = self.units[ti].pos;
        let team = self.units[ti].team;

        let reward: u32 = match kind {
            Kind::Hero => 150,
            Kind::Minion => 25,
            Kind::Tower => 100,
            Kind::Nexus => 0,
        };

        if kind == Kind::Hero {
            self.units[ti].respawn = 5.0 + 1.5 * level as f32;
            if is_player {
                self.deaths += 1;
            }
            if killer == Some(0) {
                self.kills += 1;
            }
        }

        if kind != Kind::Nexus {
            self.fxs.push(Fx::ring(pos, 30.0, fade(team_color(team), 0.7), 0.3));
        }

        if let Some(k) = killer {
            if k < 4 {
                self.gain_xp(k, reward);
            }
        }
    }

    // Опыт герою; при повышении уровня растут HP и урон.
    fn gain_xp(&mut self, ui: usize, amount: u32) {
        let u = &mut self.units[ui];
        u.xp += amount;
        while u.level < MAX_LEVEL && u.xp >= xp_need(u.level) {
            u.xp -= xp_need(u.level);
            u.level += 1;
            u.max_hp += 80.0;
            u.hp += 80.0;
            u.dmg += 6.0;
        }
    }

    // Цель для автоатаки: ближайший живой враг в радиусе атаки.
    // Приоритет: герой, миньон, башня, нексус.
    fn pick_attack_target(&self, ui: usize) -> Option<usize> {
        let me = &self.units[ui];
        let mut best: Option<(u8, f32, usize)> = None;
        for (i, u) in self.units.iter().enumerate() {
            if i == ui || u.team == me.team || u.hp <= 0.0 {
                continue;
            }
            let d = me.pos.distance(u.pos);
            if d > me.range + u.radius {
                continue;
            }
            let prio: u8 = match u.kind {
                Kind::Hero => 0,
                Kind::Minion => 1,
                Kind::Tower => 2,
                Kind::Nexus => 3,
            };
            let better = match best {
                None => true,
                Some((bp, bd, _)) => prio < bp || (prio == bp && d < bd),
            };
            if better {
                best = Some((prio, d, i));
            }
        }
        best.map(|b| b.2)
    }

    // Движение ботов и миньонов по маршруту. Если враг в радиусе атаки — стоят.
    fn ai_direction(&mut self, ui: usize) -> Vec2 {
        if self.pick_attack_target(ui).is_some() {
            return vec2(0.0, 0.0);
        }
        let u = &mut self.units[ui];
        while u.wp < u.route.len() && u.pos.distance(u.route[u.wp]) < 40.0 {
            u.wp += 1;
        }
        if u.wp >= u.route.len() {
            return vec2(0.0, 0.0);
        }
        (u.route[u.wp] - u.pos).normalize_or_zero()
    }

    // Обновление героя: кулдауны, респаун, движение, атака, способности ботов.
    fn update_hero(&mut self, ui: usize, dt: f32) {
        {
            let u = &mut self.units[ui];
            for c in u.cds.iter_mut() {
                *c = (*c - dt).max(0.0);
            }
            u.slow = (u.slow - dt).max(0.0);
            u.atk_timer -= dt;
        }

        if self.units[ui].hp <= 0.0 {
            self.units[ui].respawn -= dt;
            if self.units[ui].respawn <= 0.0 {
                let u = &mut self.units[ui];
                u.hp = u.max_hp;
                u.pos = u.home;
                u.slow = 0.0;
                u.wp = 0;
                u.cds = [0.0; 4];
            }
            return;
        }

        let dir = if self.units[ui].is_player {
            let d = self.move_input();
            if d.length_squared() > 0.01 {
                self.face = d.normalize();
            }
            d
        } else {
            self.ai_direction(ui)
        };

        {
            let u = &mut self.units[ui];
            let factor = if u.slow > 0.0 { 0.5 } else { 1.0 };
            let spd = u.speed * factor;
            u.pos += dir * spd * dt;
            u.pos.x = u.pos.x.clamp(0.0, WORLD_W);
            u.pos.y = u.pos.y.clamp(0.0, WORLD_H);
        }

        if self.units[ui].atk_timer <= 0.0 {
            if let Some(t) = self.pick_attack_target(ui) {
                let dmg = self.units[ui].dmg;
                let period = self.units[ui].atk_period;
                self.damage(t, dmg, Some(ui));
                self.units[ui].atk_timer = period;
            }
        }

        // Бот использует способности по вражескому герою в зоне действия.
        if !self.units[ui].is_player {
            if let Some(t) = self.pick_attack_target(ui) {
                if self.units[t].kind == Kind::Hero {
                    let tp = self.units[t].pos;
                    let dist = self.units[ui].pos.distance(tp);
                    if dist < 300.0 && self.units[ui].cds[0] <= 0.0 {
                        self.cast(ui, 0, tp);
                    }
                    if dist < 170.0 && self.units[ui].cds[1] <= 0.0 {
                        self.cast(ui, 1, tp);
                    }
                    if dist < 400.0 && self.units[ui].cds[3] <= 0.0 {
                        self.cast(ui, 3, tp);
                    }
                }
            }
        }
    }

    // Снаряды: полёт, попадание в первого врага-героя или миньона.
    fn update_projs(&mut self, dt: f32) {
        let mut hits: Vec<(f32, usize, usize)> = Vec::new();

        for pi in 0..self.projs.len() {
            let p = self.projs[pi];
            if p.life <= 0.0 {
                continue;
            }
            let np = p.pos + p.vel * dt;
            self.projs[pi].pos = np;
            self.projs[pi].life -= dt;

            let mut hit = None;
            for (ui, u) in self.units.iter().enumerate() {
                if u.team != p.team
                    && u.hp > 0.0
                    && (u.kind == Kind::Hero || u.kind == Kind::Minion)
                    && np.distance(u.pos) < u.radius + p.radius
                {
                    hit = Some(ui);
                    break;
                }
            }

            if let Some(ui) = hit {
                hits.push((p.dmg, p.owner, ui));
                self.projs[pi].life = 0.0;
            }
        }

        for (dmg, owner, ui) in hits {
            self.damage(ui, dmg, Some(owner));
        }
        self.projs.retain(|p| p.life > 0.0);
    }
}
// ===================== Часть 3 из 3 =====================
// Обновление мира, спавн миньонов, камера, отрисовка, интерфейс и main.

impl Game {
    // Метеоры R: таймер падения, при падении урон по области.
    fn update_meteors(&mut self, dt: f32) {
        let mut landed: Vec<Meteor> = Vec::new();
        for m in self.meteors.iter_mut() {
            m.t -= dt;
            if m.t <= 0.0 {
                landed.push(*m);
            }
        }
        self.meteors.retain(|m| m.t > 0.0);

        for m in landed {
            self.fxs.push(Fx::ring(m.pos, m.radius, ORANGE, 0.4));
            self.area_damage(m.pos, m.radius, m.dmg, m.team, m.owner, 0.0);
        }
    }

    // Башни и миньоны: миньоны идут по маршруту, все атакуют по таймеру.
    fn update_other(&mut self, ui: usize, dt: f32) {
        if self.units[ui].hp <= 0.0 {
            return;
        }
        self.units[ui].atk_timer -= dt;

        if self.units[ui].kind == Kind::Minion {
            let dir = self.ai_direction(ui);
            let u = &mut self.units[ui];
            u.pos += dir * u.speed * dt;
            u.pos.x = u.pos.x.clamp(0.0, WORLD_W);
            u.pos.y = u.pos.y.clamp(0.0, WORLD_H);
        }

        if self.units[ui].atk_timer <= 0.0 {
            if let Some(t) = self.pick_attack_target(ui) {
                let dmg = self.units[ui].dmg;
                let period = self.units[ui].atk_period;
                self.damage(t, dmg, Some(ui));
                self.units[ui].atk_timer = period;
            }
        }
    }

    // Новая волна миньонов с обеих баз. Миньоны добавляются в конец списка.
    fn spawn_wave(&mut self) {
        for team in [Team::Blue, Team::Red] {
            for i in 0..MINIONS_PER_WAVE {
                let p = spawn_point(team, 2 + i);
                self.units.push(Unit::minion(team, p, route(team)));
            }
        }
    }

    // Один кадр игрового мира.
    fn update(&mut self, dt: f32) {
        self.time += dt;

        self.handle_touch();
        if is_key_pressed(KeyCode::Q) {
            self.cast_player(0);
        }
        if is_key_pressed(KeyCode::W) {
            self.cast_player(1);
        }
        if is_key_pressed(KeyCode::E) {
            self.cast_player(2);
        }
        if is_key_pressed(KeyCode::R) {
            self.cast_player(3);
        }

        for f in self.fxs.iter_mut() {
            f.t += dt;
        }
        self.fxs.retain(|f| f.t < f.dur);

        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_timer = MINION_PERIOD;
            self.spawn_wave();
        }

        for i in 0..self.units.len() {
            match self.units[i].kind {
                Kind::Hero => self.update_hero(i, dt),
                Kind::Minion | Kind::Tower => self.update_other(i, dt),
                Kind::Nexus => {}
            }
        }

        self.update_projs(dt);
        self.update_meteors(dt);

        // Удаляем только мёртвые миньоны. Герои, башни и нексусы сохраняют индексы 0..10.
        self.units
            .retain(|u| !(u.kind == Kind::Minion && u.hp <= 0.0));

        if self.units[RED_NEXUS].hp <= 0.0 {
            self.state = GameState::Win;
        } else if self.units[BLUE_NEXUS].hp <= 0.0 {
            self.state = GameState::Lose;
        }
    }

    // Камера следует за игроком и не выходит за границы карты.
    fn camera(&self) -> Camera2D {
        let sw = screen_width();
        let sh = screen_height();
        let scale = view_scale(sh);
        let vw = sw / scale;
        let vh = sh / scale;
        let p = self.units[0].pos;

        let cx = if vw >= WORLD_W {
            WORLD_W * 0.5
        } else {
            p.x.clamp(vw * 0.5, WORLD_W - vw * 0.5)
        };
        let cy = if vh >= WORLD_H {
            WORLD_H * 0.5
        } else {
            p.y.clamp(vh * 0.5, WORLD_H - vh * 0.5)
        };

        Camera2D::from_display_rect(Rect::new(cx - vw * 0.5, cy - vh * 0.5, vw, vh))
    }

    // Мир: земля, дорожка, базы, юниты, снаряды, метеоры, эффекты.
    fn draw_world(&self) {
        draw_rectangle(0.0, 0.0, WORLD_W, WORLD_H, Color::new(0.1, 0.14, 0.11, 1.0));

        let grid = Color::new(1.0, 1.0, 1.0, 0.04);
        let mut gx = 0.0;
        while gx <= WORLD_W {
            draw_line(gx, 0.0, gx, WORLD_H, 1.0, grid);
            gx += 200.0;
        }
        let mut gy = 0.0;
        while gy <= WORLD_H {
            draw_line(0.0, gy, WORLD_W, gy, 1.0, grid);
            gy += 200.0;
        }

        let l = lane();
        for w in l.windows(2) {
            draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 90.0, Color::new(0.18, 0.2, 0.24, 1.0));
        }
        for w in l.windows(2) {
            draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 2.0, Color::new(0.3, 0.33, 0.38, 1.0));
        }

        for team in [Team::Blue, Team::Red] {
            let p = base_pos(team);
            draw_circle(p.x, p.y, 110.0, fade(team_color(team), 0.12));
        }

        for u in &self.units {
            if u.kind == Kind::Nexus || u.kind == Kind::Tower {
                draw_unit(u);
            }
        }
        for u in &self.units {
            if u.kind == Kind::Minion {
                draw_unit(u);
            }
        }
        for u in &self.units {
            if u.kind == Kind::Hero {
                draw_unit(u);
            }
        }

        let me = &self.units[0];
        if me.hp > 0.0 {
            draw_circle_lines(me.pos.x, me.pos.y, me.range, 2.0, fade(WHITE, 0.15));
        }

        for p in &self.projs {
            draw_circle(p.pos.x, p.pos.y, p.radius, team_color(p.team));
            draw_circle_lines(p.pos.x, p.pos.y, p.radius, 2.0, WHITE);
        }

        for m in &self.meteors {
            let k = (1.0 - m.t / 0.9).clamp(0.0, 1.0);
            draw_circle(m.pos.x, m.pos.y, m.radius * k, fade(ORANGE, 0.25 + 0.3 * k));
            draw_circle_lines(m.pos.x, m.pos.y, m.radius, 4.0, fade(ORANGE, 0.9));
        }

        for f in &self.fxs {
            let k = (f.t / f.dur).clamp(0.0, 1.0);
            draw_circle_lines(
                f.pos.x,
                f.pos.y,
                f.radius * (0.3 + 0.7 * k),
                4.0,
                fade(f.color, f.color.a * (1.0 - k)),
            );
        }
    }

    // Полный кадр: мир в камере, затем интерфейс в экранных координатах.
    fn draw(&self) {
        clear_background(Color::new(0.05, 0.06, 0.08, 1.0));
        let cam = self.camera();
        set_camera(&cam);
        self.draw_world();
        set_default_camera();
        self.draw_hud();
    }

    // Интерфейс: таймер, полосы нексусов, статистика, джойстик, кнопки, итог.
    // Текст на английском: встроенный шрифт macroquad не содержит кириллицу.
    fn draw_hud(&self) {
        let sw = screen_width();
        let sh = screen_height();
        let s = ui_scale(sh);
        let hero = &self.units[0];

        // Полосы нексусов: синяя слева, красная справа.
        let blue = &self.units[BLUE_NEXUS];
        let red = &self.units[RED_NEXUS];
        let bh = 10.0 * s;
        bar(
            sw * 0.25,
            12.0 * s,
            sw * 0.25 - 6.0,
            bh,
            blue.hp / blue.max_hp,
            team_color(Team::Blue),
        );
        bar(
            sw * 0.5 + 6.0,
            12.0 * s,
            sw * 0.25 - 6.0,
            bh,
            red.hp / red.max_hp,
            team_color(Team::Red),
        );
        draw_center(&fmt_time(self.time), sw * 0.5, 44.0 * s, 20.0 * s, WHITE);

        // Статистика игрока.
        let fs = 18.0 * s;
        let x = 16.0 * s;
        draw_text("PYRA", x, 36.0 * s, fs, WHITE);
        draw_text(&format!("LV {}", hero.level), x + 70.0 * s, 36.0 * s, fs, YELLOW);
        bar(
            x,
            44.0 * s,
            180.0 * s,
            12.0 * s,
            hero.hp / hero.max_hp,
            Color::new(0.3, 0.9, 0.4, 1.0),
        );
        draw_text(
            &format!("XP {}/{}", hero.xp, xp_need(hero.level)),
            x,
            74.0 * s,
            14.0 * s,
            LIGHTGRAY,
        );
        draw_text(
            &format!("KILLS {}   DEATHS {}", self.kills, self.deaths),
            x,
            94.0 * s,
            14.0 * s,
            LIGHTGRAY,
        );
        if hero.hp <= 0.0 {
            draw_text(
                &format!("Respawn in {:.0}s", hero.respawn.ceil()),
                x,
                114.0 * s,
                16.0 * s,
                ORANGE,
            );
        }
        draw_text("PC: WASD move, QWER skills", x, 134.0 * s, 13.0 * s, GRAY);

        // Джойстик: основание и ручка, ручка ограничена радиусом.
        if self.joy_id.is_some() {
            let r = JOY_RADIUS * s;
            let off = self.joy_pos - self.joy_origin;
            let len = off.length();
            let knob = if len > r {
                self.joy_origin + off * (r / len)
            } else {
                self.joy_pos
            };
            draw_circle_lines(self.joy_origin.x, self.joy_origin.y, r, 3.0, fade(WHITE, 0.4));
            draw_circle(knob.x, knob.y, 26.0 * s, fade(WHITE, 0.5));
        }

        // Кнопки способностей Q, W, E, R. Затемнение показывает перезарядку.
        let centers = skill_centers(sw, sh);
        let br = skill_radius(sh);
        let labels = ["Q", "W", "E", "R"];
        for slot in 0..4 {
            let c = centers[slot];
            let cd = hero.cds[slot];
            draw_circle(c.x, c.y, br, fade(team_color(Team::Blue), 0.35));
            draw_circle_lines(c.x, c.y, br, 3.0, WHITE);
            if cd > 0.0 {
                let k = (cd / SKILL_CD[slot]).clamp(0.0, 1.0);
                draw_circle(c.x, c.y, br * k, fade(BLACK, 0.6));
                draw_center(&format!("{:.0}", cd.ceil()), c.x, c.y, 18.0 * s, WHITE);
            } else {
                draw_center(labels[slot], c.x, c.y, 22.0 * s, WHITE);
            }
        }

        // Экран окончания игры.
        if self.state != GameState::Play {
            draw_rectangle(0.0, 0.0, sw, sh, fade(BLACK, 0.6));
            let (msg, col) = match self.state {
                GameState::Win => ("VICTORY", YELLOW),
                _ => ("DEFEAT", RED),
            };
            draw_center(msg, sw * 0.5, sh * 0.45, 56.0 * s, col);
            draw_center(
                "Tap the screen or press Enter to play again",
                sw * 0.5,
                sh * 0.55,
                18.0 * s,
                WHITE,
            );
        }
    }
}

// Масштаб мира: видимая высота поля боя около 900 единиц.
fn view_scale(sh: f32) -> f32 {
    sh / 900.0
}

// Отрисовка одного юнита и его полоски HP.
fn draw_unit(u: &Unit) {
    if u.hp <= 0.0 {
        return;
    }
    let c = team_color(u.team);
    let (x, y) = (u.pos.x, u.pos.y);

    match u.kind {
        Kind::Nexus => {
            draw_circle(x, y, u.radius, fade(c, 0.35));
            draw_circle_lines(x, y, u.radius, 6.0, c);
            draw_circle(x, y, u.radius * 0.45, c);
        }
        Kind::Tower => {
            let h = u.radius;
            draw_rectangle(x - h, y - h, h * 2.0, h * 2.0, c);
            draw_rectangle_lines(x - h, y - h, h * 2.0, h * 2.0, 3.0, WHITE);
        }
        Kind::Minion => {
            draw_circle(x, y, u.radius, c);
            draw_circle_lines(x, y, u.radius, 2.0, WHITE);
        }
        Kind::Hero => {
            draw_circle(x, y, u.radius, c);
            let edge = if u.is_player { YELLOW } else { WHITE };
            draw_circle_lines(x, y, u.radius, 3.0, edge);
            draw_center(&format!("{}", u.level), x, y, 16.0, WHITE);
        }
    }

    let bw = match u.kind {
        Kind::Nexus => 130.0,
        Kind::Tower => 60.0,
        _ => u.radius * 2.6,
    };
    let by = y - u.radius - 14.0;
    bar(x - bw * 0.5, by, bw, 5.0, u.hp / u.max_hp, Color::new(0.3, 0.9, 0.4, 1.0));
}

// Полоска с фоном. ratio от 0 до 1.
fn bar(x: f32, y: f32, w: f32, h: f32, ratio: f32, color: Color) {
    draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.6));
    draw_rectangle(x, y, w * ratio.clamp(0.0, 1.0), h, color);
}

// Время в формате MM:SS.
fn fmt_time(t: f32) -> String {
    let s = t as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

// Текст, отцентрованный относительно точки (x, y).
fn draw_center(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let d = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x - d.width * 0.5, y + d.height * 0.5, size, color);
}

#[macroquad::main("Nova Arena")]
async fn main() {
    let mut game = Game::new();
    loop {
        if game.state == GameState::Play {
            let dt = get_frame_time().min(0.05);
            game.update(dt);
        } else {
            let tapped = touches()
                .iter()
                .any(|t| matches!(t.phase, TouchPhase::Started));
            if tapped || is_key_pressed(KeyCode::Enter) {
                game = Game::new();
            }
        }
        game.draw();
        next_frame().await;
    }
}

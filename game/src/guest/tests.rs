use super::*;
use ok_pak_common::{
    rig::Joint,
    versus::{body_overlap, contacts},
};

fn step(g: &mut [Guest; 2], pads: [Pad; 2]) {
    let seen = [g[0].view(), g[1].view()];
    for i in 0..2 {
        g[i].step(pads[i], &seen[1 - i], Vec3::X, Phase::Fight);
    }
    let seen = [g[0].view(), g[1].view()];
    for h in contacts([&seen[0], &seen[1]]) {
        g[h.attacker].connected(&h);
        g[1 - h.attacker].hit(&h, &seen[h.attacker]);
    }
    let by = Vec3::X * body_overlap(&g[0].body(), &g[1].body(), Vec3::X) / 2.;
    g[0].shift(-by);
    g[1].shift(by);
}
fn place(g: &mut [Guest; 2], apart: f32) {
    let at = [Vec3::X * -apart / 2., Vec3::X * apart / 2.];
    (0..2).for_each(|i| g[i].reset(at[i], at[1 - i]));
    step(g, [pad(0); 2]);
}
fn pad(buttons: u8) -> Pad {
    Pad { buttons, ..Pad::default() }
}
fn wait(g: &mut [Guest; 2], pads: [Pad; 2], ticks: u32) {
    (0..ticks).for_each(|_| step(g, pads));
}
/// Lets a throw go on to its end; how it left the other.
fn throws(g: &mut [Guest; 2], escape: bool, who: &str) -> View {
    let other = g[1].view();
    g[0].begin_grab(&other);
    let long = (0..900).find(|_| {
        let over = g[0].step_grab(escape);
        assert!(g[0].partner_pose().iter().chain(&g[0].matrices()).all(|m| m.is_finite()), "{who}");
        over
    });
    assert!(long.is_some(), "{who}: a throw without an end");
    let v = g[0].victim();
    g[1].release(&v);
    v
}

/// `BUSHIDO_BLADE2_ASSETS`: a folder of `convert`. Everybody, with every weapon, stands, cuts, throws, falls and wins.
#[test]
fn everybody_fights() {
    let Some(root) = std::env::var_os("BUSHIDO_BLADE2_ASSETS") else { return };
    let root = &std::path::PathBuf::from(root);
    let everybody: Vec<_> = names().into_iter().flat_map(choices).collect();
    assert_eq!(everybody.len(), 37 * 6 + 2);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let one = || {
        let mut bad = vec![];
        while let Some(&(who, arm)) = everybody.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            bad.extend(fights(root, who, arm));
        }
        bad
    };
    let bad: Vec<String> = std::thread::scope(|scope| {
        let each: Vec<_> = (0..8).map(|_| scope.spawn(one)).collect();
        each.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} faults\n{}", bad.len(), bad.join("\n"));
}

fn fights(root: &std::path::Path, who: usize, arm: usize) -> Vec<String> {
    let mut bad = vec![];
    let read = |f: &str| std::fs::read(root.join(f)).with_context(|| f.to_owned());
    let id = &format!("{} {arm}", FIGHTERS[who].file);
    let me = Guest::load(who, arm, &read).unwrap_or_else(|e| panic!("{id}: {e:#}"));
    things(who, arm).iter().for_each(|t| assert!(root.join(&t.1).exists(), "{id}: {t:?}"));
    let data = Arc::clone(&me.data);
    let (clips, book) = (&data.clips, &data.book);
    let rig = me.rig();
    let bone = |j| rig.bind[rig.slot(j).unwrap()].w_axis.truncate();
    assert!(bone(Joint::HandL).x < -0.4 && bone(Joint::HandR).x > 0.4 && bone(Joint::Head).y > 1.2, "{id}");
    assert!(bone(Joint::FootL).x < -0.05 && bone(Joint::FootL).y < 0.2, "{id}: {:?}", bone(Joint::FootL));
    // no blow is without a command
    if !book.spare.is_empty() {
        bad.push(format!("{id}: no command for {:?}", book.spare));
    }
    assert_eq!(book.stances.len(), if data.clips.gun { 1 } else { 3 }, "{id}");
    let mut g = [me.clone(), me];
    for s in 0..book.stances.len() {
        place(&mut g, 2.6);
        g[0].stance = s;
        g[0].stand();
        wait(&mut g, [pad(0); 2], 40);
        let feet = [Joint::FootL, Joint::FootR].map(|j| g[0].matrices()[rig.slot(j).unwrap()].w_axis.y);
        if !feet.iter().all(|y| (0.1..0.4).contains(y)) {
            bad.push(format!("{id}: feet at {feet:?} in stance {s}"));
        }
        // the four ways, and a jump that ends
        for (k, p) in [Pad { left: true, ..pad(0) }, Pad { right: true, ..pad(0) }].into_iter().enumerate() {
            let was = g[0].at.x;
            wait(&mut g, [p, pad(0)], 30);
            let went = (g[0].at.x - was) * [-1., 1.][k];
            if !(0.1..1.2).contains(&went) {
                bad.push(format!("{id}: walks {went} in stance {s}, way {k}"));
            }
            wait(&mut g, [pad(0); 2], 12);
        }
        let was = g[0].at.z;
        wait(&mut g, [Pad { down: true, ..pad(0) }, pad(0)], 3);
        wait(&mut g, [pad(0); 2], 30);
        if (g[0].at.z - was).abs() < 0.4 {
            bad.push(format!("{id}: no step aside in stance {s}: {}", g[0].at.z - was));
        }
        wait(&mut g, [Pad { up: true, ..pad(0) }, pad(0)], 24);
        let high = g[0].at.y;
        wait(&mut g, [pad(0); 2], 80);
        if high < 0.5 || g[0].at.y != 0. || !g[0].free() {
            bad.push(format!("{id}: a jump to {high} in stance {s}, then {:?}", g[0].act));
        }
    }
    let to = flat(g[1].at - g[0].at).normalize();
    assert!(g[0].view().forward.dot(to) > 0.99 && g[1].view().forward.dot(to) < -0.99, "{id}");
    // each blow hurts somebody who is at the right distance, and ends; a guard holds what is not low
    for n in book.reached() {
        let clip = &clips.all[&n];
        let (mut best, mut told) = (0, String::new());
        for gap in [0.8, 1.4, 2., 2.8, 3.6, 4.6, 6.] {
            place(&mut g, gap);
            g[0].strike(n);
            let long = (0..400).find(|_| {
                step(&mut g, [pad(0); 2]);
                g[0].free()
            });
            best = best.max(10000 - g[1].health);
            told += &format!(" {gap}:{}", 10000 - g[1].health);
            if long.is_none() {
                bad.push(format!("{id}: blow {n} does not end, {}", g[0].motion()));
            }
        }
        let lies = book.rising.values().any(|r| *r == n);
        if best == 0 && !lies {
            bad.push(format!("{id}: blow {n} {} hurts nobody:{told} {:?}", clip.kind, clip.strikes));
        }
        if best > 5200 {
            bad.push(format!("{id}: blow {n} takes {best}"));
        }
    }
    for gap in [1.2, 1.8] {
        for side in 0..2 {
            place(&mut g, gap);
            let Some(n) = g[0].blow(side, 5) else { continue };
            g[0].strike(n);
            // (away from the other, who may rush past)
            for _ in 0..40 {
                let right = g[0].at.x < g[1].at.x;
                step(&mut g, [pad(0), Pad { right, left: !right, ..pad(0) }]);
            }
            let level = clips.all[&n].strikes.iter().any(|s| s.height < 0.42 * clips.bones.scale);
            if g[1].health < 10000 && !level && g[0].at.x < g[1].at.x {
                bad.push(format!("{id}: blow {n} goes through a guard: {}", g[1].health));
            }
        }
    }
    // the leap, and what is thrown
    if book.stances[0].lunge.is_some() {
        let hurts = [2., 2.6, 3.2].iter().any(|gap| {
            place(&mut g, *gap);
            g[0].lunge();
            wait(&mut g, [pad(0); 2], 120);
            assert!(g[0].free(), "{id}: a leap without an end: {}", g[0].motion());
            g[1].health < 10000
        });
        if !hurts {
            bad.push(format!("{id}: the leap misses"));
        }
    }
    for low in [false, true] {
        let hurts = [1., 1.5, 2.4].iter().any(|gap| {
            place(&mut g, *gap);
            step(&mut g, [Pad { down: low, ..pad(8) }, pad(0)]);
            wait(&mut g, [pad(0); 2], 160);
            assert!(g[0].free() && g[0].at.y == 0., "{id}: {}", g[0].motion());
            g[1].health < 10000
        });
        if !hurts {
            bad.push(format!("{id}: what they throw (low: {low}) hurts nobody"));
        }
    }
    // each throw ends on the floor, or is broken
    for way in 0..5 {
        for escape in [false, true] {
            place(&mut g, 0.9);
            step(&mut g, [pad(3), pad(0)]);
            let other = g[1].view();
            assert!(g[0].grab(&other).is_some_and(|x| x.touches(&other)), "{id} takes hold of nobody");
            g[0].dirs.push_front([5, 6, 4, 2, 8][way]);
            let v = throws(&mut g, escape, id);
            let far = flat(v.position - g[0].position()).length();
            let right = if escape { v.health == 10000 && !v.down } else { v.health < 8500 && v.down };
            if !right || !(0.1..4.).contains(&far) {
                bad.push(format!("{id}: throw {way}, broken {escape}, leaves {} and {far} m", v.health));
            }
        }
    }
    // who fell gets up, on the belly and on the back
    for n in [data.dam[0], clips.common("DTH")[2]] {
        place(&mut g, 2.6);
        g[0].start(Fall, n);
        wait(&mut g, [pad(0); 2], 300);
        if !g[0].free() {
            bad.push(format!("{id}: does not get up after {n}: {:?}", g[0].act));
        }
    }
    assert!(g[0].win(Vec3::ZERO, Vec3::Z) > 60);
    wait(&mut g, [pad(0); 2], 200);
    assert!(g[0].matrices().iter().all(|m| m.is_finite()));
    // two who play by themselves hit each other
    place(&mut g, 2.6);
    g.iter_mut().for_each(|g| g.set_cpu(true));
    let mut lowest = [10000; 2];
    for _ in 0..2400 {
        step(&mut g, [pad(0); 2]);
        (0..2).for_each(|i| lowest[i] = lowest[i].min(g[i].health));
        let other = g[1].view();
        if g[0].grab(&other).is_some_and(|x| x.touches(&other)) {
            throws(&mut g, false, id);
        }
    }
    if lowest.iter().all(|h| *h == 10000) {
        bad.push(format!("{id}: nobody hits by themselves"));
    }
    println!("{id}: {} blows, by themselves {lowest:?}", book.reached().len());
    bad
}

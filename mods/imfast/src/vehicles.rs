// Horizon's own `Game::guest_move_vehicle` (crates/horizon-client/src/game/network/lan_vehicles.rs at commit 0342a42), copied on
// December 29, 2026, with the changes marked `imfast:`. This file stays under Horizon's licence, LGPL-3.0.
// `python3 tools/imfast/same_as_horizon.py` shows that nothing else is different.
use super::*;

// `imfast:` a trait, because the launcher builds this outside the crate that `Game` is from.
pub trait MoveVehicle {
    fn fnr_imfast_move_vehicle(&mut self, conn: u32, p: &play::MoveVehicleRequest);
}

impl MoveVehicle for Game<'_> {
    /// `ServerGamePacketListenerImpl.handleMoveVehicle`: the boat or the
    /// saddled horse its rider drives goes where the client says, unless it
    /// moved too quickly or wrongly; then it stays, and the client is told
    /// where it is.
    fn fnr_imfast_move_vehicle(&mut self, conn: u32, p: &play::MoveVehicleRequest) {
        let controls_vehicle = self
            .lan
            .as_ref()
            .and_then(|host| host.hub.guest(conn))
            .and_then(|g| g.vehicle)
            .is_none_or(|v| self.guest_controls_vehicle(conn, v));
        let Some(host) = self.lan.as_ref() else {
            return;
        };
        let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return;
        };
        let [x, y, z] = p.position;
        if contains_invalid_values(p.position, p.yaw, p.pitch) {
            self.lan.as_mut().unwrap().hub.kick(
                conn,
                translatable("multiplayer.disconnect.invalid_vehicle_movement", &[]),
            );
            return;
        }
        let g = &host.hub.guests[gi];
        if g.awaiting_teleport.is_some() || !g.client_loaded() {
            return;
        }
        // Only the vehicle's controlling passenger moves it: the move of a
        // player in a boat's second seat is ignored (#11541).
        if !controls_vehicle {
            return;
        }
        let allow_flight = host.hub.config.allow_flight;
        let (vehicle, good) = (g.vehicle, g.vehicle_good);
        let back = |host: &mut LanHost, position: Vec3, yaw: f32| {
            let packet = play::MoveVehicle {
                position: [position.x, position.y, position.z],
                yaw,
                pitch: 0.0,
            };
            host.hub.send_to(conn, &C::MoveVehicle(packet));
        };
        // Only a boat, and a mount its rider's client moves (a horse, a
        // harnessed happy ghast, a saddled nautilus), are driven by their
        // rider (getControllingPassenger); a minecart that is elsewhere
        // on the client is put back.
        let boat = vehicle.and_then(|v| self.boats.iter().position(|b| b.id == v));
        let mount = vehicle.and_then(|v| {
            self.mobs
                .iter()
                .position(|m| m.id == v && equine::moved_by_client(m))
        });
        // The vehicle's id, kind, position, rotation, motion, box, step height
        // and ground.
        let (id, old, yaw, velocity, bounds, step, on_ground) = if let Some(i) = boat {
            let b = &self.boats[i];
            (
                b.id,
                b.position,
                b.yaw,
                b.velocity,
                b.bounds(),
                0.0,
                b.on_ground,
            )
        } else if let Some(i) = mount {
            let m = &self.mobs[i];
            // `maxUpStep`: its rider controls it, so at least 1.
            let step = m.max_up_step(&self.motion.attributes);
            (
                m.id,
                m.position,
                m.yaw,
                m.velocity,
                m.bounds(),
                step,
                m.on_ground,
            )
        } else {
            if let Some(c) = vehicle.and_then(|v| self.carts.iter().find(|c| c.id == v))
                && c.position.distance_squared(Vec3::new(x, y, z)) > 1.0
            {
                back(self.lan.as_mut().unwrap(), c.position, c.yaw);
            }
            return;
        };
        let good = good.map_or(old, |g| Vec3::new(g[0], g[1], g[2]));
        let target = Vec3::new(
            x.clamp(-3.0E7, 3.0E7),
            y.clamp(-2.0E7, 2.0E7),
            z.clamp(-3.0E7, 3.0E7),
        );
        // imfast: "moved too quickly" is gone here.
        // A living mount on a climbable has no fall, before its move: a move
        // put back below keeps that.
        if let Some(i) = mount
            && self.mobs[i].on_climbable(&self.mob_world_base(&[]))
        {
            self.mobs[i].fall_distance = 0.0;
        }
        // vehicle.move(PLAYER, target - lastGood) with the vehicle's
        // collisions: where it can't follow the client (a quarter block off,
        // the height aside), it moved wrongly. A Player-cause move through
        // the move gate (arismoko/horizon#2414); PR 1a records the movement unchanged.
        let mut scene = SceneCollisions {
            world: &self.world,
            binding: self.collision,
            subject: None,
        };
        let wanted = target.subtract(good);
        // The vehicle's type name only if a listener asks for it (arismoko/horizon#2414: no
        // string on a move nobody listens to).
        let kind = || match (boat, mount) {
            (Some(i), _) => std::borrow::Cow::Owned(self.boats[i].entity_type()),
            (None, Some(i)) => std::borrow::Cow::Borrowed(&*self.mobs[i].kind.id),
            // Unreachable: the vehicle was a boat or a mount, or it returned.
            (None, None) => std::borrow::Cow::Borrowed(""),
        };
        let mut gate = horizon_client::move_gate::armed_with(
            &self.loop_context,
            id,
            kind,
            MoverType::Player,
            wanted,
        );
        let wanted = gate.delta();
        // A listener's decision that is not the request (arismoko/horizon#2414, ruling 5):
        // the driver is put back whatever the distance - the flag comes from
        // the gate, not from the numbers.
        let overridden = gate.overridden();
        let resolved = horizon_client::move_gate::scene_resolve(
            &mut gate, &mut scene, bounds, wanted, step, on_ground,
        )
        .unwrap_or(wanted);
        let reached = old.add_vector(resolved);
        // imfast: "moved wrongly" is gone here.
        let free_before = scene.unobstructed(bounds).unwrap_or(true);
        // isEntityCollidingWithAnythingNew: a box that was free is not there.
        let moved_box = bounds.move_by(target.subtract(old));
        let free_after = scene
            .unobstructed(moved_box.deflate(Vec3::new(1.0E-5, 1.0E-5, 1.0E-5)))
            .unwrap_or(true);
        // Entity.move's applyMovementEmissionAndPlaySound runs on the server,
        // before the checks: a living mount's hoof steps, gallops and swim
        // strokes go from here to every player in range, its rider too, and
        // its step game event to the sculk around (#20784). A move put back
        // below has already stepped.
        if let Some(i) = mount {
            let mut m = self.mobs[i].clone();
            let mut steps = Vec::new();
            m.client_moved_emission(&self.mob_world_base(&[]), old, wanted, resolved, &mut steps);
            self.mobs[i] = m;
            let _ = self.handle_mob_events(steps);
        }
        // Entity.move in `vehicle.move`, before the checks: a long move through
        // water or a reset block resets the fall, which a move put back keeps
        // (`absSnapTo` restores only the position).
        if let Some(i) = mount {
            self.mobs[i].fall_distance =
                self.vehicle_fall_reset(self.mobs[i].fall_distance, old, resolved);
        } else if let Some(i) = boat {
            let reset = self.vehicle_fall_reset(self.boats[i].fall_distance, old, resolved);
            self.boats.update(i, |boat| boat.fall_distance = reset);
        }
        // An overridden decision is put back from wherever the vehicle starts:
        // the free-old-box exemption is the distance test's (review round 1),
        // like the hub's unobstructed-start check.
        if overridden || (free_before && !free_after) {
            // imfast: the original leaves Java nothing to log here. A move that another mod changed is still logged.
            if overridden {
                log::warn!("vehicle {id} moved wrongly");
            }
            back(self.lan.as_mut().unwrap(), old, yaw);
            return;
        }
        // clientVehicleIsFloating: the move didn't go down a step, the vehicle hadn't come down onto
        // something on its last move (`verticalCollisionBelow` before this one), and nothing but air is
        // around its box grown by 0.0625 and stretched 0.55 down (water holds a boat up). A flying or
        // no-gravity mount, and a server that allows flight, never float: an adult happy ghast is a
        // flying vehicle (`HappyGhast.isFlyingVehicle`). With `[anticheat] lenient_floating` (off by
        // default, the Season 3 server's rule) neither does any flying or levitating mount, nor a
        // vehicle resting on a happy ghast or a shulker.
        let lenient = self
            .lan
            .as_ref()
            .and_then(|lan| lan.hub.anticheat.as_ref())
            .is_some_and(|ac| ac.config.lenient_floating);
        let (gravity, never_floats) = match mount {
            Some(i) => {
                let m = &self.mobs[i];
                let flying =
                    m.species() == horizon_client::mobs::Species::HappyGhast && !m.is_baby();
                (
                    0.08,
                    m.no_gravity
                        || flying
                        || (lenient
                            && (m.kind.flags.flying || m.has_effect("minecraft:levitation"))),
                )
            }
            None => (0.04, boat.is_some_and(|i| self.boats[i].no_gravity)),
        };
        let around = moved_box
            .inflate(Vec3::new(0.0625, 0.0625, 0.0625))
            .expand_towards(Vec3::new(0.0, -0.55, 0.0));
        let corner = |max: bool| {
            [Axis::X, Axis::Y, Axis::Z].map(|a| if max { around.max(a) } else { around.min(a) })
        };
        let no_blocks = no_blocks_in(
            &self.world,
            corner(false),
            corner(true),
            &self.lan.as_ref().unwrap().hub.encoder,
        );
        let v_min = corner(false);
        let v_max = corner(true);
        let vehicle_on_solid_mob = lenient
            && self.mobs.iter().enumerate().any(|(mi, m)| {
                if mount == Some(mi) || !m.alive() {
                    return false;
                }
                let (half, top_lo, top_hi) = match m.species() {
                    horizon_client::mobs::Species::HappyGhast if !m.is_baby() => (2.0, 4.0, 4.0),
                    horizon_client::mobs::Species::Shulker => (0.5, 1.0, 1.5),
                    _ => return false,
                };
                let v_cx = (v_min[0] + v_max[0]) * 0.5;
                let v_cz = (v_min[2] + v_max[2]) * 0.5;
                let v_half = ((v_max[0] - v_min[0]) * 0.5).max((v_max[2] - v_min[2]) * 0.5);
                let reach = v_half + half;
                (v_cx - m.position.x).abs() <= reach
                    && (v_cz - m.position.z).abs() <= reach
                    && moved_box.min(Axis::Y) >= m.position.y + top_lo - 0.15
                    && moved_box.min(Axis::Y) <= m.position.y + top_hi + 0.55
            });
        self.lan.as_mut().unwrap().hub.guests.update(gi, |g| {
            // `ServerChunkCache.move` after `absSnapTo` of the accepted move.
            g.release_tickets();
            g.vehicle_good = Some([target.x, target.y, target.z]);
            let rested = std::mem::replace(
                &mut g.vehicle_rests,
                wanted.y < 0.0 && resolved.y != wanted.y,
            );
            g.vehicle_floating = wanted.y >= -0.03125
                && !rested
                && !allow_flight
                && !never_floats
                && no_blocks
                && !vehicle_on_solid_mob;
            g.vehicle_gravity = gravity;
            // handleMoveVehicle's `handlePlayerKnownMovement(clientDeltaMovement)`:
            // a rider sends no position of its own, so the move it gave its vehicle
            // is the player's known movement (ServerPlayer.getKnownSpeed), which a
            // spear charge reads as the speed it stabs with. `ClientTickEnd` keeps
            // it for the tick like any other move.
            g.set_known_movement([target.x - old.x, target.y - old.y, target.z - old.z], true);
        });
        if let Some(i) = mount {
            let mut m = self.mobs[i].clone();
            let mut events = Vec::new();
            let mut lent = horizon_client::health::LentLevel::take(&mut self.world);
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let w = self.mob_world_base(&[]);
                // absSnapTo: where and how its rider's client turned it; the
                // rider sits on it from its own ride tick.
                let delta = target.subtract(m.position);
                m.position = target;
                m.yaw = p.yaw;
                m.head_pitch = p.pitch;
                // setOnGroundWithMovement and doCheckFallDamage with the client's
                // ground and move: a landing hurts the horse and its riders.
                let mut level = horizon_client::health::DamageLevel::lent(
                    &self.world,
                    self.pack.assets.registry,
                    &mut lent,
                    Some(self.items()),
                    Some(&self.pack.block_registries),
                    &self.damage_hooks,
                )
                .with_attributes(&self.motion.attributes)
                .with_epoch(self.native_lifecycle.epoch())
                .with_entity_attachments(&self.entity_attachments);
                m.client_moved_fall(&w, &mut level, delta, p.on_ground, &mut events);
            }));
            lent.give_back(&mut self.world);
            if let Err(panic) = outcome {
                std::panic::resume_unwind(panic);
            }
            self.mobs[i] = m;
            // propagateFallToPassengers reaches the guests through `host`: it is out
            // of `self.lan` while their packet is handled.
            let falls: Vec<(u32, f64, f32)> = events
                .iter()
                .filter_map(|e| match *e {
                    horizon_client::mobs::MobEvent::FallToPassengers {
                        mob,
                        distance,
                        modifier,
                    } => Some((mob, distance, modifier)),
                    _ => None,
                })
                .collect();
            // LivingEntity.checkFallDamage's landing crumbs go to every player
            // (`sendParticles`), the guests too.
            let (dust, events): (Vec<_>, Vec<_>) = events
                .into_iter()
                .partition(|e| matches!(e, horizon_client::mobs::MobEvent::LandingDust { .. }));
            for e in dust {
                if let horizon_client::mobs::MobEvent::LandingDust {
                    state,
                    at,
                    count,
                    speed,
                } = e
                {
                    self.landing_dust(state, Vec3::new(at[0], at[1], at[2]), count, speed);
                }
            }
            let _ = self.handle_mob_events(events);
            for (mob, distance, modifier) in falls {
                let riders: Vec<u32> = self
                    .lan
                    .as_ref()
                    .unwrap()
                    .hub
                    .guests
                    .iter()
                    .filter(|g| g.vehicle == Some(mob))
                    .map(|g| g.conn)
                    .collect();
                for conn in riders {
                    self.guest_hit_by(conn, |g| g.rider_fall_damage(distance, modifier));
                }
            }
            return;
        }
        let Some(i) = boat else {
            return;
        };
        self.boats.update(i, |b| {
            b.previous = old;
            // A player-driven boat keeps no delta movement on the server:
            // `AbstractBoat.tick`'s non-authoritative branch zeroes it every
            // tick and `vehicle.move(PLAYER, …)` restitutes from that zero.
            // Storing the client's displacement here instead would broadcast
            // it as `SetEntityMotion` (the tracker's velocity), and the
            // `floatBoat` snap displacement on land→water entry then plunges
            // the driver's boat under water, where it sticks.
            b.velocity = Vec3::ZERO;
            b.position = target;
            b.previous_yaw = b.yaw;
            b.previous_pitch = b.pitch;
            b.yaw = p.yaw;
            b.on_ground = p.on_ground;
            horizon_client::entities::check_body_support(
                &mut SceneCollisions {
                    world: &self.world,
                    binding: self.collision,
                    subject: None,
                },
                b.position,
                b.bounds(),
                b.on_ground,
                Some(target.subtract(old)),
                None,
                &mut b.support,
            );
        });
        self.record_boat_end_portal_contact(id, old, reached, target, moved_box);
        // handleMoveVehicle's `vehicle.move` counts the fall
        // (AbstractBoat.checkFallDamage); the server's baseTick resets it in
        // water (updateFluidInteraction), which this boat's skipped tick
        // doesn't run.
        use super::super::entity::Entity as _;
        let mut probe = self.boats[i].clone();
        let in_water = probe
            .push_by_fluid(&self.world, &self.res.motion().fluids, &self.loop_context)
            .0
            > 0.0;
        // The long move reset ran before collision validation.
        let fall = if in_water {
            0.0
        } else {
            self.boat_fall(&self.boats[i], resolved.y)
        };
        self.boats.update(i, |b| b.fall_distance = fall);
        let seat = self.player_boat_seat(i);
        let Some(host) = self.lan.as_mut() else {
            return;
        };
        host.hub.guests.update(gi, |g| {
            g.previous_position = g.position;
            g.position = [seat.x, seat.y, seat.z];
        });
    }
}

import balance from "./combat-balance.json" with { type: "json" };

export const BASE_HULL = balance.base;
function weaponUpgrade(level) {
  return Math.max(0, Math.min(balance.weapon.max_level, Math.trunc(Number(level) || 0)));
}
export function weaponDamage(shipId, level) {
  const {base_by_ship, level_step} = balance.weapon;
  const upgrade = weaponUpgrade(level);
  const base = Object.hasOwn(base_by_ship, shipId) ? base_by_ship[shipId] : base_by_ship.mekik;
  return base + upgrade * level_step;
}
export function weaponCooldownMs(level) {
  const {cooldown_ms, cooldown_step_ms, minimum_cooldown_ms} = balance.weapon;
  return Math.max(minimum_cooldown_ms, cooldown_ms - weaponUpgrade(level) * cooldown_step_ms);
}
// Bases take small sustained hits, not the full damage dealt to ships.
export function baseStrikeDamage(shipId, level) {
  return Math.max(1, Math.floor(weaponDamage(shipId, level) / BASE_HULL.damage_divisor));
}
export function convoyHealth(shipId, damage = 0) {
  const spec = Object.hasOwn(balance.convoy, shipId) ? balance.convoy[shipId] : balance.convoy.yuk_gemisi;
  return {hp: Math.max(0,spec.hull - Math.max(0,damage-spec.shield)), max_hp:spec.hull,
    shield: Math.max(0,spec.shield-damage), max_shield:spec.shield};
}

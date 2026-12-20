import balance from "./combat-balance.json" with { type: "json" };

export const BASE_HULL = balance.base;
export function weaponDamage(shipId, level) {
  const {base_by_ship, max_level, level_step} = balance.weapon;
  const upgrade = Math.max(0, Math.min(max_level, Math.trunc(Number(level) || 0)));
  const base = Object.hasOwn(base_by_ship, shipId) ? base_by_ship[shipId] : base_by_ship.mekik;
  return base + upgrade * level_step;
}
export function convoyHealth(shipId, damage = 0) {
  const spec = Object.hasOwn(balance.convoy, shipId) ? balance.convoy[shipId] : balance.convoy.yuk_gemisi;
  return {hp: Math.max(0,spec.hull - Math.max(0,damage-spec.shield)), max_hp:spec.hull,
    shield: Math.max(0,spec.shield-damage), max_shield:spec.shield};
}

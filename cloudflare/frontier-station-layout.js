// The two legacy built stations used origin-centered placement, one inside Mavi Dev.
// Keep station identity, stock, founders, prices and parked ships unchanged.
export const FRONTIER_STATION_RELOCATIONS = [
  { id: "sinir_damari_platformu_441", old: [-3342,-260,4437], pos: [-45300,1400,-55700] },
  { id: "esik_maden_kursusu_452", old: [-1563,260,1001], pos: [-33600,2000,-44900] },
];

export async function relocateFrontierStations(db) {
  // Existing DBs migrate lazily with the live Worker. Every dependent change and
  // the station itself share the same coordinates guard and D1 transaction.
  const statements = [];
  for (const {id, old, pos} of FRONTIER_STATION_RELOCATIONS) {
    const pending = `EXISTS (SELECT 1 FROM dynamic_stations
      WHERE id=?4 AND system_id='sinir' AND pos_x=?5 AND pos_y=?6 AND pos_z=?7)`;
    const bind = sql => db.prepare(sql).bind(...pos,id,...old);
    statements.push(
      bind(`UPDATE pilots SET pos_x=?1,pos_y=?2,pos_z=?3
        WHERE system_id='sinir' AND docked_station_id=?4 AND ${pending}`),
      bind(`UPDATE guests SET pos_x=?1,pos_y=?2,pos_z=?3
        WHERE system_id='sinir' AND docked_station_id=?4 AND ${pending}`),
      // The old track ends at the wrong location. Stop it once without changing
      // the pilot's balance, fuel or last known position; no active track in the
      // new coordinates will be affected on later requests.
      db.prepare(`UPDATE pilots SET autopilot_json=NULL,
        last_notice='İstasyon taşındı. Otopilot rotasını yeniden başlatın.'
        WHERE CASE WHEN json_valid(autopilot_json)
          THEN json_extract(autopilot_json,'$.target_station_id') END = ?1
        AND EXISTS (SELECT 1 FROM dynamic_stations WHERE id=?1 AND system_id='sinir'
          AND pos_x=?2 AND pos_y=?3 AND pos_z=?4)`).bind(id,...old),
      bind(`UPDATE station_projects SET pos_x=?1,pos_y=?2,pos_z=?3
        WHERE id=?4 AND system_id='sinir' AND ${pending}`),
      bind(`UPDATE dynamic_stations SET pos_x=?1,pos_y=?2,pos_z=?3
        WHERE id=?4 AND system_id='sinir' AND pos_x=?5 AND pos_y=?6 AND pos_z=?7`),
    );
  }
  await db.batch(statements);
}

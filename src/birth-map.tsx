import { ExternalLink, Globe2, MapPin, Pencil, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api } from "./api";
import type { BirthPlace, Entity } from "./model";

const OSM = "https://www.openstreetmap.org";

function mapLinks(place: BirthPlace) {
  const { latitude, longitude } = place;
  if (
    latitude === null ||
    longitude === null ||
    !Number.isFinite(latitude) ||
    !Number.isFinite(longitude) ||
    Math.abs(latitude) > 85.0511 ||
    Math.abs(longitude) > 180
  )
    return null;
  const latitudeMargin = 0.045;
  const longitudeMargin = latitudeMargin / Math.cos((latitude * Math.PI) / 180);
  const west = Math.max(-180, longitude - longitudeMargin);
  const east = Math.min(180, longitude + longitudeMargin);
  const south = Math.max(-85.0511, latitude - latitudeMargin);
  const north = Math.min(85.0511, latitude + latitudeMargin);
  const parameters = new URLSearchParams({
    bbox: [west, south, east, north].map((value) => value.toFixed(5)).join(","),
    layer: "mapnik",
    marker: [latitude, longitude].join(","),
  });
  return {
    embed: `${OSM}/export/embed.html?${parameters}`,
    full: `${OSM}/?mlat=${latitude}&mlon=${longitude}#map=12/${latitude}/${longitude}`,
  };
}

export function BirthMap({
  sample,
  revision,
  birth,
  onEditPlace,
}: {
  sample: boolean;
  revision: number;
  birth: Entity | null;
  onEditPlace: (id: string) => void;
}) {
  const { t } = useTranslation();
  const [places, setPlaces] = useState<BirthPlace[] | null>(null);
  const [active, setActive] = useState<BirthPlace | null>(null);
  const [enabled, setEnabled] = useState(false);
  const [search, setSearch] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    void api
      .birthPlaces(sample)
      .then((rows) => {
        if (!current) return;
        setPlaces(rows);
        setError("");
        setActive((previous) => {
          const requested =
            birth &&
            rows.find((place) =>
              place.id
                ? place.id === birth.data.placeId
                : place.name === birth.data.placeText.trim(),
            );
          return (
            requested ??
            rows.find(
              (place) =>
                place.id === previous?.id && place.name === previous?.name,
            ) ??
            rows.find((place) => mapLinks(place)) ??
            rows[0] ??
            null
          );
        });
      })
      .catch((failure: unknown) => {
        if (current) setError(String(failure));
      });
    return () => {
      current = false;
    };
  }, [sample, revision, birth]);

  const links = active && mapLinks(active);
  const shown =
    places?.filter((place) =>
      place.name
        .toLocaleLowerCase()
        .includes(search.trim().toLocaleLowerCase()),
    ) ?? [];
  const open = (url: string) =>
    void api
      .openMap(url)
      .catch((failure: unknown) => setError(String(failure)));

  return (
    <section className="birth-map">
      <header className="birth-map-header">
        <div>
          <h1>{t("birthPlaces")}</h1>
          {sample && <p className="muted">{t("treeExample")}</p>}
        </div>
        {enabled && (
          <button
            className="btn btn-compact"
            type="button"
            onClick={() => setEnabled(false)}
          >
            {t("stopMap")}
          </button>
        )}
      </header>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="birth-map-layout">
        <div className="birth-list">
          <label className="search-field">
            <Search size={16} />
            <input
              value={search}
              onChange={(event) => setSearch(event.currentTarget.value)}
              aria-label={t("findPlace")}
              placeholder={t("findPlace")}
            />
          </label>
          {!places && !error && (
            <p className="muted" role="status">
              {t("loading")}
            </p>
          )}
          {places && !shown.length && (
            <p className="muted">{t(search ? "noMatch" : "noBirthPlaces")}</p>
          )}
          {shown.map((place) => (
            <button
              type="button"
              key={place.id || place.name}
              className="birth-list-row"
              aria-pressed={active === place}
              onClick={() => setActive(place)}
            >
              <MapPin size={16} aria-hidden="true" />
              <span>
                <strong>{place.name}</strong>
                <small>{t("birthCount", { count: place.count })}</small>
              </span>
            </button>
          ))}
        </div>
        <div className="birth-map-view">
          {active && (
            <div className="birth-map-location">
              <div>
                <h2>{active.name}</h2>
                <p className="muted">
                  {links
                    ? `${active.latitude}, ${active.longitude}`
                    : t("noCoordinates")}
                </p>
              </div>
              <div className="panel-actions">
                {active.id && !sample && (
                  <button
                    className="btn btn-compact"
                    type="button"
                    onClick={() => onEditPlace(active.id)}
                  >
                    <Pencil size={14} />
                    {t("editPlace")}
                  </button>
                )}
                <button
                  type="button"
                  className="btn btn-compact"
                  onClick={() =>
                    open(
                      links
                        ? links.full
                        : `${OSM}/search?${new URLSearchParams({ query: active.name })}`,
                    )
                  }
                >
                  <ExternalLink size={14} />
                  {t(links ? "openOsm" : "searchOsm")}
                </button>
              </div>
            </div>
          )}
          {enabled && links && active ? (
            <iframe
              key={links.embed}
              title={t("osmView", { place: active.name })}
              src={links.embed}
              sandbox="allow-scripts allow-same-origin"
              referrerPolicy="no-referrer"
            />
          ) : (
            <div className="osm-placeholder">
              <Globe2 size={37} strokeWidth={1.3} aria-hidden="true" />
              <p>
                {t(
                  active
                    ? links
                      ? "mapConsent"
                      : "addMapCoordinates"
                    : "pickBirthPlace",
                )}
              </p>
              {links && (
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => setEnabled(true)}
                >
                  {t("loadMap")}
                </button>
              )}
            </div>
          )}
          <footer>© OpenStreetMap contributors</footer>
        </div>
      </div>
    </section>
  );
}

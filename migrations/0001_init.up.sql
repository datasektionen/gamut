CREATE DOMAIN color AS CHAR(7) CHECK (VALUE ~ '^#[0-9a-f]{6}$');

CREATE TABLE committee (
    id                UUID        NOT NULL    DEFAULT gen_random_uuid(),
    name              TEXT        NOT NULL    CHECK (name <> ''),
    foreground_color  color       NOT NULL,
    background_color  color       NOT NULL,
    highlight_color   color       NOT NULL,
    svg_icon          TEXT        NOT NULL    CHECK (svg_icon <> ''),

    PRIMARY KEY (id)
);

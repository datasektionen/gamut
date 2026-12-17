job "gamut" {
  type = "service"

  group "gamut" {
    network {
      port "http" { }
    }

    service {
      name     = "gamut"
      port     = "http"
      provider = "nomad"
      tags = [
        "traefik.enable=true",
        "traefik.http.routers.gamut.rule=Host(`gamut.datasektionen.se`)",
        "traefik.http.routers.gamut.tls.certresolver=default",
      ]
    }

    task "gamut" {
      driver = "docker"

      config {
        image = var.image_tag
        ports = ["http"]
      }

      template {
        data        = <<ENV
{{ with nomadVar "nomad/jobs/gamut" }}
DATABASE_URL=postgresql://gamut:{{ .database_password }}@postgres.dsekt.internal:5432/gamut
APP_SECRET={{ .app_secret }}
HIVE_SECRET={{ .hive_api_key }}
OIDC_CLIENT_SECRET={{ .oidc_secret }}
{{ end }}
PORT={{ env "NOMAD_PORT_http" }}
RUST_LOG=info
HIVE_URL=https://hive.datasektionen.se/api/v1
OIDC_PROVIDER=https://sso.datasektionen.se/op
OIDC_CLIENT_ID=gamut
OIDC_REDIRECT_URL=https://gamut.datasektionen.se/auth/callback
ENV
        destination = "local/.env"
        env         = true
      }

      resources {
        memory = 64
      }
    }
  }
}

variable "image_tag" {
  type = string
  default = "ghcr.io/datasektionen/gamut:latest"
}

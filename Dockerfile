# The living reserve on a server: the world without graphics, the map drawn now and then, the page and the bot
# (server/main.py). The game itself is played from the Godot editor as before; nothing here is needed for that.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl unzip python3-minimal python3 tini xvfb xauth \
      libgl1 libgl1-mesa-dri libglx-mesa0 libegl1 libxcursor1 libxinerama1 libxrandr2 libxi6 libxkbcommon0 libfontconfig1 libasound2t64 libpulse0 libdbus-1-3 \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL -o /tmp/g.zip https://github.com/godotengine/godot/releases/download/4.6.2-stable/Godot_v4.6.2-stable_linux.x86_64.zip \
    && echo "30e6b6d141f0cd5bebd629ad1d0ef1324e60091bb20662d026b402ba58c59937  /tmp/g.zip" | sha256sum -c \
    && unzip -q /tmp/g.zip -d /opt && mv /opt/Godot_v4.6.2-stable_linux.x86_64 /usr/local/bin/godot && rm /tmp/g.zip
WORKDIR /game
COPY . .
RUN HOME=/tmp/h godot --headless --path /game --import 2>&1 | tail -3 && rm -rf /tmp/h && useradd -r -u 10001 -m reserve && mkdir -p /data && chown reserve /data && chmod 1777 /data
ENV DATA_DIR=/data PORT=3000 PYTHONUNBUFFERED=1
USER reserve
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 CMD curl -fsS http://127.0.0.1:3000/api/health
ENTRYPOINT ["tini", "-g", "--"]
CMD ["python3", "server/main.py"]

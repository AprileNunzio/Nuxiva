FROM dunglas/frankenphp:1-php8.3-alpine
RUN adduser -D -u 10001 app \
    && setcap -r /usr/local/bin/frankenphp \
    && chown -R app:app /data/caddy /config/caddy
WORKDIR /app
COPY Caddyfile /etc/frankenphp/Caddyfile
COPY public public
COPY site site
USER app
EXPOSE 8080

<?php

declare(strict_types=1);

const SITE = __DIR__ . '/../site';
const MAX_BODY = 16384;
const WINDOW = 60;
const LIMIT = 5;
const HEADERS = [
    'Content-Security-Policy' => "default-src 'none'; style-src 'self'; img-src 'self' https:; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    'Strict-Transport-Security' => 'max-age=63072000; includeSubDomains',
    'X-Content-Type-Options' => 'nosniff',
    'Referrer-Policy' => 'no-referrer',
    'Permissions-Policy' => 'camera=(), microphone=(), geolocation=()',
    'Cross-Origin-Opener-Policy' => 'same-origin',
    'Cross-Origin-Resource-Policy' => 'same-origin',
];
const TYPES = ['html' => 'text/html; charset=utf-8', 'css' => 'text/css; charset=utf-8', 'txt' => 'text/plain; charset=utf-8', 'xml' => 'application/xml'];

function respond(int $status, string $type, string $body): never
{
    http_response_code($status);
    header_remove('X-Powered-By');
    foreach (HEADERS as $name => $value) {
        header("$name: $value");
    }
    header("Content-Type: $type");
    echo $body;
    exit;
}

function json(int $status, array $payload): never
{
    respond($status, 'application/json', json_encode($payload, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE));
}

function allowed(string $client): bool
{
    $file = sys_get_temp_dir() . '/{{NAME}}-rate-' . hash('sha256', $client);
    $now = time();
    $handle = fopen($file, 'c+');
    if ($handle === false || !flock($handle, LOCK_EX)) {
        return false;
    }
    $hits = array_filter(array_map('intval', explode(',', (string) stream_get_contents($handle))), fn (int $t): bool => $t > $now - WINDOW);
    $ok = count($hits) < LIMIT;
    if ($ok) {
        $hits[] = $now;
    }
    ftruncate($handle, 0);
    rewind($handle);
    fwrite($handle, implode(',', $hits));
    flock($handle, LOCK_UN);
    fclose($handle);
    return $ok;
}

function contact(): never
{
    if ((int) ($_SERVER['CONTENT_LENGTH'] ?? 0) > MAX_BODY) {
        json(413, ['error' => 'payload_too_large']);
    }
    if (!str_starts_with((string) ($_SERVER['CONTENT_TYPE'] ?? ''), 'application/json')) {
        json(415, ['error' => 'json_required']);
    }
    try {
        $data = json_decode((string) file_get_contents('php://input', length: MAX_BODY), true, 4, JSON_THROW_ON_ERROR);
    } catch (JsonException) {
        json(400, ['error' => 'malformed']);
    }
    if (!is_array($data) || array_diff(array_keys($data), ['name', 'email', 'message']) !== []) {
        json(422, ['error' => 'invalid']);
    }
    $name = trim((string) ($data['name'] ?? ''));
    $email = trim((string) ($data['email'] ?? ''));
    $message = trim((string) ($data['message'] ?? ''));
    $valid = mb_strlen($name) >= 1 && mb_strlen($name) <= 100
        && filter_var($email, FILTER_VALIDATE_EMAIL) !== false
        && mb_strlen($message) >= 1 && mb_strlen($message) <= 5000;
    if (!$valid) {
        json(422, ['error' => 'invalid']);
    }
    if (!allowed((string) ($_SERVER['REMOTE_ADDR'] ?? 'unknown'))) {
        json(429, ['error' => 'too_many_requests']);
    }
    json(202, ['status' => 'received']);
}

function page(string $path): never
{
    $name = $path === '/' ? 'index.html' : ltrim($path, '/');
    if (!preg_match('/^[a-z0-9-]+(\.(html|css|txt|xml))?$/', $name)) {
        respond(404, TYPES['txt'], 'not found');
    }
    if (!str_contains($name, '.')) {
        $name .= '.html';
    }
    $file = realpath(SITE . '/' . $name);
    $root = realpath(SITE);
    if ($file === false || $root === false || !str_starts_with($file, $root . DIRECTORY_SEPARATOR) || !is_file($file)) {
        respond(404, TYPES['txt'], 'not found');
    }
    respond(200, TYPES[pathinfo($file, PATHINFO_EXTENSION)] ?? TYPES['txt'], (string) file_get_contents($file));
}

$path = (string) parse_url((string) ($_SERVER['REQUEST_URI'] ?? '/'), PHP_URL_PATH);
$method = (string) ($_SERVER['REQUEST_METHOD'] ?? 'GET');

match (true) {
    $path === '/api/health' && $method === 'GET' => json(200, ['status' => 'ok']),
    $path === '/api/contact' && $method === 'POST' => contact(),
    $method === 'GET' || $method === 'HEAD' => page($path),
    default => json(405, ['error' => 'method_not_allowed']),
};

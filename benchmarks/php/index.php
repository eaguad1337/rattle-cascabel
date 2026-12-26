<?php
// Plain PHP with no framework, on PHP's built-in server.
$path = parse_url($_SERVER['REQUEST_URI'], PHP_URL_PATH);
if (preg_match('#^/hello/([^/]+)$#', $path, $match)) {
    header('Content-Type: text/plain; charset=utf-8');
    echo 'Hello, ' . rawurldecode($match[1]) . '!';
} elseif ($path === '/json') {
    header('Content-Type: application/json');
    echo json_encode(['message' => 'Hello, World!']);
} else {
    http_response_code(404);
}

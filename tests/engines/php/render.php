<?php

// Renders the templates in the JSON on stdin, as tests/engines/mod.rs sends
// them, in Twig.

require __DIR__.'/vendor/autoload.php';

$twig = new Twig\Environment(new Twig\Loader\ArrayLoader(), ['autoescape' => false]);

$render = function (array $request) use ($twig): array {
    try {
        return ['outputs' => [$twig->createTemplate($request['template'])->render($request['data'])]];
    } catch (Twig\Error\Error $error) {
        return ['error' => $error->getMessage()];
    }
};

$requests = json_decode(stream_get_contents(STDIN), true, flags: JSON_THROW_ON_ERROR);
echo json_encode(array_map($render, $requests), JSON_THROW_ON_ERROR);

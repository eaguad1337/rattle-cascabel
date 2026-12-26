const express = require('express');

const app = express();
app.disable('x-powered-by');
app.get('/hello/:name', (request, response) => {
  response.type('text/plain').send(`Hello, ${request.params.name}!`);
});
app.get('/json', (request, response) => {
  response.json({ message: 'Hello, World!' });
});
app.listen(3000, '127.0.0.1');

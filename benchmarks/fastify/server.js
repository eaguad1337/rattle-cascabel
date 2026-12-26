const fastify = require('fastify')({ logger: false });

fastify.get('/hello/:name', (request, reply) => {
  reply.type('text/plain; charset=utf-8').send(`Hello, ${request.params.name}!`);
});
fastify.get('/json', () => ({ message: 'Hello, World!' }));
fastify.listen({ port: 3000, host: '127.0.0.1' });

from flask import Flask, jsonify

app = Flask(__name__)


@app.get("/hello/<name>")
def hello(name):
    return f"Hello, {name}!", 200, {"Content-Type": "text/plain; charset=utf-8"}


@app.get("/json")
def json_route():
    return jsonify(message="Hello, World!")

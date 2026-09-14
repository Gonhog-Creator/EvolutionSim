import base64
import io
import os

from PIL import Image

from ..procedural import generate as generate_procedural


def generate_openai(prompt: str, size: int, seed: int) -> Image.Image:
    import openai

    client = openai.OpenAI()
    result = client.images.generate(
        model="dall-e-3",
        prompt=prompt,
        size="1024x1024",
        quality="standard",
        n=1,
        response_format="b64_json",
    )
    return Image.open(io.BytesIO(base64.b64decode(result.data[0].b64_json))).convert("RGBA")


def generate_stability(prompt: str, size: int, seed: int) -> Image.Image:
    import requests

    api_key = os.environ.get("STABILITY_API_KEY", "")
    if not api_key:
        raise RuntimeError("STABILITY_API_KEY not set")
    response = requests.post(
        "https://api.stability.ai/v1/generation/stable-diffusion-xl-v1-0/text-to-image",
        headers={"Authorization": f"Bearer {api_key}", "Accept": "application/json"},
        json={
            "text_prompts": [{"text": prompt, "weight": 1.0}],
            "cfg_scale": 7,
            "width": size,
            "height": size,
            "samples": 1,
            "seed": seed,
            "steps": 30,
        },
        timeout=120,
    )
    if response.status_code != 200:
        raise RuntimeError(f"Stability API error: {response.status_code} {response.text}")
    return Image.open(io.BytesIO(base64.b64decode(response.json()["artifacts"][0]["base64"]))).convert(
        "RGBA"
    )


def generate_sd(prompt: str, size: int, seed: int) -> Image.Image:
    import requests

    response = requests.post(
        "http://127.0.0.1:7860/sdapi/v1/txt2img",
        json={
            "prompt": prompt,
            "seed": seed,
            "width": size,
            "height": size,
            "steps": 25,
            "cfg_scale": 7,
            "sampler_name": "DPM++ 2M Karras",
        },
        timeout=120,
    )
    if response.status_code != 200:
        raise RuntimeError(f"SD API error: {response.status_code}")
    return Image.open(io.BytesIO(base64.b64decode(response.json()["images"][0]))).convert("RGBA")


BACKENDS = {
    "openai": generate_openai,
    "stability": generate_stability,
    "sd": generate_sd,
    "procedural": generate_procedural,
}

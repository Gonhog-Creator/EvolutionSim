extends Control

signal start_simulation
signal stop_simulation
signal set_speed(speed: float)

@onready var start_button = $VBoxContainer/StartButton
@onready var stop_button = $VBoxContainer/StopButton
@onready var speed_slider = $VBoxContainer/HSpeed/SpeedSlider
@onready var speed_label = $VBoxContainer/HSpeed/SpeedValue
@onready var stats_label = $VBoxContainer/Stats

func _ready():
    start_button.connect("pressed", Callable(self, "_on_start_pressed"))
    stop_button.connect("pressed", Callable(self, "_on_stop_pressed"))
    speed_slider.connect("value_changed", Callable(self, "_on_speed_changed"))
    
    # Initial state
    set_simulation_running(false)

func set_simulation_running(running: bool):
    start_button.disabled = running
    stop_button.disabled = !running

func update_stats(stats: Dictionary):
    stats_label.text = """
    Population: %d
    Time: %.1f s
    Speed: %.1fx
    """ % [
        stats.get("population", 0),
        stats.get("time", 0.0),
        stats.get("speed", 1.0)
    ]

# Signal Handlers
func _on_start_pressed():
    emit_signal("start_simulation")

func _on_stop_pressed():
    emit_signal("stop_simulation")

func _on_speed_changed(value: float):
    speed_label.text = "%.1fx" % value
    emit_signal("set_speed", value)

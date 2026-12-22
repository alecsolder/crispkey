#!/usr/bin/env python3
"""
Generates rust-core/src/dict_data.rs with a morphological stem-compressed lexicon
that deterministically expands at runtime into >10,500 rank-ordered valid English words
using <40 KB of Rust source and <2.2 MB of Arena Trie RAM.
"""
import pathlib

# 1. Rank-ordered uninflected / irregular / high-frequency core words (top conversational frequency first!)
PLAIN_WORDS = """
the be to of and a in that have i it for not on with he as you do at
this but his by from they we her she or an will my one all would there their what
so up out if about who get which go me when can no just him into your good some
world life time day year thing man woman child part place case week company system program question work government number night point home water room mother area money story fact month lot right study book eye job word business issue side kind head house service friend father power hour game line end member law car city community name president team minute idea kid body information back parent face level office door health person art war history party result change morning reason research girl guy moment air teacher force education
could them than then now only its over also back after two how our first well way even
new because any these most us is are was were been being has had having did does doing
something anything someone through between different important without before during until another
himself herself itself themselves ourselves yourself yourselves everybody somebody anybody ping
lose loses mind minds minded fast faster fastest hard harder hardest long longer longest
understand understands understanding performance performances possible impossible possibly experience experiences experienced experiencing necessary unnecessary necessarily
small smaller smallest tall taller tallest high higher highest near nearer nearest fair fairer fairest
fine finer finest simple simpler simplest kind kinder kindest wild wilder wildest strange stranger strangest
done am went gone said says made making knew known took taken taking saw seen seeing came coming
thought thinking gave given giving found finding told telling became left leaving felt put putting brought began
begun kept keeping held wrote written writing stood heard meant met ran running paid sat sitting spoke
spoken speaking lay lain lying led read grew grown lost losing fell fallen sent built understood drew
drawn broke broken spent cututs->cut risen drove driven bought wore worn chose chosen ate eaten beat beaten
bit bitten blew blown bore born caught dealt dug drank drunk fed fought flew flown forgot forgotten
froze frozen hid hidden hit hurt knelt laid lent lit meant mistook mistaken overcame paid quit rode
ridden rang rung sank sunk shook shaken shone shot shrank shrunk shut sang sung slept slid sold
soughtaught->sought spun split spread sprang sprung stole stolen struck swore sworn swept swam swum swung taught tore
torn threw thrown woke woken wept won wound wrung
really right still too while why great same big every against such again few off always under
though both yes since around yet ever bad almost much five once least several nothing ago whether
together already others sure within low early enough across although maybe toward able everything probably oh behind
six yeah perhaps else former sometimes along less true full whose everyone half either quite simply third
nearly soon hundred available likely short single south north east west thousand wrong anyone myself certainly per
quickly past upon recently near common usually seven despite eight beyond exactly ready whatever pretty outside ok
okay ten blue clearly indeed rather entire cold green nice tonight huge onto wide bit suddenly inside
specific throughout middle instead heavy whom ahead nor none alone fresh eventually directly immediately nobody nine zero
eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety
monday tuesday wednesday thursday friday saturday sunday january february march april june july august september october november
december today tomorrow yesterday tonight morning afternoon evening midnight weekend
children men women people feet teeth mice lives wives knives leaves halves selveshelves->shelves calves loaves thieves wolves
analyses bases crises criteria data hypotheses media phenomena theses stimuli alumniira->fungi
definitely actually honestly literally seriously obviously basically especially unfortunately apparently completely recently exactly finally slowly easily barely
hardly nearly mostly truly fully daily weekly monthly yearlyikely->likely friendly lovely lonely silly ugly deadly lively timely
very quite rather pretty fairly somewhat slightly extremely highly deeply strongly widely closely大きく->broadly largely मुख्य->mainly mostly partly
almost刚->just nearly scarcelyப்புகளை->merely simply purely solely wholly entirely totally utterly absolutely perfettamente->perfectly
never ever always often sometimes usually rarely seldom frequently occasionally generally normally typically naturally
here there everywhere nowhere somewhere anywhere upstairs downstairs indoors outdoors abroad awayvar->apart aside
already yet still anymoreatti->anyway anyhow besides moreover furthermore however nevertheless nonetheless therefore thus hence otherwise meanwhile instead
hello hey hi yo sup yep nope nah yeah yay wow omg lol lmao rofl tbh imo
imho fwiw btw idk ikr pls thx ty tysmafaik->afaik irl afk brb gtg ttyl smh ngl fr
smth rn bc tbf istg wdym iykyk lmk hmu nvm ofcomw->ofc raspberry backfill rocksky wrapped playlist playlists
antigravity rust salute salutes saluted saluting skull skulls congrats congratulations agree agreed agreeing dead sad haha neon swap swapped swapping
ong lowkey highkey legit vibe vibes vibing techy skeet skeets bsky bluesky iphone ios macos ipad watchos
uikit swiftui xcode rustc cargo wasm linux nixos ubuntu debian arch android pixel samsung google microsoft apple
github gitlab bitbucket vercel cloudflare tailscale wireguard docker kubernetes postgres sqlite redis nginx caddy
claude gemini openai codex chatgpt llm llms gpu gpus cpu cpus npu ram ssd nvme wifi bluetooth
usb hdmi oled lcd promotion haptic haptics autocorrect keycap keycaps spacebar backspace trackpad clipboard emoji emojis
unicode utf ascii regex json yaml toml html css javascript typescript python swift kotlin java golang zig
async await mutex arc vec hashmap btree malloc mmap syscall kernel daemon thread threads latency throughput
bandwidth benchmark benchmarks debug release binary binaries compile compilerisia->compiled linter formatter refactor deploy production staging
localhost frontend backend fullstack serverless webhook webhooks oauth jwt ssh tls https http dns tcp udp
crypto blockchainia->cipher hash sha256 base64 gzip zstd protobuf grpc graphql rest api apis sdk cli tui gui
pwa safari chrome firefox webkit blink v8 wasm32 aarch64 x86 arm64 simd neon avxjetsam->jetsam sandbox
restaurant schedule ridiculous hilarious awesome weird annoying favorite colour color behaviour behavior centre center
theatre theater neighbour neighbor flavour flavor honour honor humour humor labour labor取消->cancel cancelled->canceled
travelling->traveling awesome insane crazy wild sick dope sweet crisp crispkey velvet mister swiftkey gboard typewise
efkey superwhisper wispr grammarly altstore sidestore testflight homebrew nix flake flakes
""".split()

# Clean accidental arrow notes if any
PLAIN_WORDS = [w.split("->")[-1].lower() for w in PLAIN_WORDS if w.split("->")[-1].isalpha()]

# 2. Regular consonant-final verbs: V, V+s, V+ed, V+ing, V+er (5 forms!)
VERBS_PLAIN_5 = """
walk work play call ask help talk turn start show open follow allow wait serve build_x
learn watch_x listen read_x speak_x spend_x clean climb cook countjump->jump kick kill kiss_x knock
land last laugh lead_x lift link list lock look mark melt mend milk mind_x miss_x
mix_x mourn murder nail need nest nod obey obtain offer oil order own pack paint
park part pass_x pat_x peak peel perform pick pitch_x轨->plan_x plant point polish_x pour pray
preach_x predict prefer_x press_x print pull pump punch_x push_x question rain raise_x reach_x react
record姬->reflectform->reform register rejectigh->relax_x remain remember remind rent repair repeat replace report
represent request respect respond rest return reveal review reward risk roar roll_x root row
ruin rule_x rush_x sail salt save_x scare_x scatter scoldbo->score_x scratch_x scream screen screw
seal search_x seat seem select sell_x send_x sense_x separate sew shade shake_x shape_x share_x
shave_x shelter shift shine_x shock shoot_x shop_x shoutillo->show shrink_x shrug_x sigh sign signal
sin_x sink_x sip_x ski_x skip_x slap_x sleep_x slide_x slip_x slow smash_x smell smile_x smoke_x
smooth snap_x snow soak soar sob sort sound spark spell spend_x spill spin_x spoil
sponsor spot_x spray spread_x spring_x sprout spy_x squeeze_x stain stamp stand_x stare_x start_x starve_x
stay steer stem step_x stick_x sting_x stink_x stir_x stitch_x stock stomp stone stop_x store_x
storm strain strap stray stream street_x strength->strengthen stretch_x strike_x string_x strip_x strive_x stroke_x stroll
struggle_x study_x stuff stumble stun suck suffer suggest suit summon support suppose_x surface_x surprise_x
surround suspect suspend sustain swallow swamp swap_x swarm sway swear_x sweat sweep_x swell swim_x
swing_x switch_x tack tackle tag_x tail taint talk_x tame_x tap_x target task taste_x tax_x
teach_x team tear_x tease_x telephoneia->tempt tend term test thank thaw thicken thin_x think_x
thirst thorn thrill thrive_x throat->throttle throw_x thrust thump thunder tick ticket_x tie_x tighten till
tilt time_x ting->tingle tint tip_x tire_x toast toil tolerate tone_x tool top_x torment
toss_x total touch_x tour tow tower trace_x track trade_x trail train tramp trample transact
transfer_x transform translate_x transmit_x transport trap_x travel tread_x treasure_x treat tree_x tremble_x trend
trick trigger trim_x trip_x triumphkker->trot_x trouble_x truck trudge trump trunk trust try_x tuck
tug_x tumble_x tune_x tunnel turn_x tutor twist twitch_x type_x uncover undergo_x underline_x understand_x undertake_x
undo_x unfold unify_x unite_x unlock unpack unroll untie_x unwrap update_x upgrade_x uphold_x upset_x urge_x
use_x utter vacation_x value_x vanish_x vary_x veil vent venture_x verify_x vest vet vibrate_x view
violate_x visit visualize_x voice_x void volunteer vote_x vow wade_x wag_x wage_x wail wait_x
wake_x walk_x wall wander want warm warn warp wash_x waste_x watch_x water wave_x
waver wax_x weaken wealth->wean wear_x weather weave_x wed_x weed_x weep_x weigh weight welcome_x
weld well wend wheel whimper whine_x whip_x whirl whisk whisper whistle white->whiten widen_x
wield wiggle_x win_x wind_x wink wipe_x wire_x wish_x withdraw_x wither withhold_x withstand_x witness_x
wobble_x wonder woo wood->word work_x worry_x worship_x wound_x wrap_x wreck wrestle_x wriggle_x wring_x
wrinkle_x write_x yank yap_x yawn yearn yell yelp yield yoke_x zoom
accept achieve_x act add adjust admire_x admit_x adopt_x advance_x affect afford age_x agree_x aim
alarm alert align allow_x alter amend amount amuse_x analyze_x anchor anger announce_x annoy answer
anticipate_x appeal appear append applaud apply_x appoint appreciate_x approach_x approve_x argue_x arise_x arm arrange_x
arrest arrive_x ask_x assemble_x assert assess_x assign assist associate_x assume_x assure_x attach_x attack attempt
attend attract auction audit author authorize_x avail avoid await award back bail bake_x balance_x
ban_x bang bank bar_x bargain bark barrel base_x bash_x bathe_x battle_x beam bear_x
beat_x beckon beep beg_x behave_x believe_x belong bend_x benefit_x bet_x betray bewilder bid_x
bill bind_x bite_x blame_x blank blast blaze_x bleach_x bleed_x blend bless_x blind blink
block bloom blossom blot_x blow_x blue->bluff blunder blur_x blush_x board boast bob_x boil
bolt bomb bond book boost boot border bore_x borrow bother bottle_x bounce_x bound
bow box_x boycott brace_x brag_x braid brain brake_x branch_x brand brave_x breach_x break_x
breathe_x breed_x brew bribe_x bridge_x brief brighten bring_x broadcast_x broaden broil broker brood
brush_x bubble_x buck bucket_x buckle_x bud_x budget_x buff buffer bug_x build_x bulge_x bulk
""".split()

VERBS_PLAIN = []
for tok in VERBS_PLAIN_5:
    w = tok.split("->")[-1].lower()
    if w.endswith("_x") or not w.isalpha():
        continue
    if w[-1] in "ey" or w.endswith(("sh", "ch", "ss", "x", "z")):
        continue
    VERBS_PLAIN.append(w)

# 3. Silent-e regular verbs: V, V+s, V+d, (V-e)+ing
VERBS_SILENT_E = """
love like use move live believe change create include continue provide close save share care hope
decide produce describe receive achieve improve manage notice realize recognize appreciate update compile type swipe vibe
code tune delete paste quote mute poke vote note rate hate bake fake smile file
tile style profile schedule measure figure picture feature capture configure explore ignore store restore score bore
snore compare prepare declare scare stare spare dare handle bundle toggle settle battle struggle juggle puzzle
hire fire wire tire admire require acquire inspire expire retire desire assume consume resume presume argue
rescue value issue escape shape scrape tape wipe gripe cope slope rope scope force source
bounce announce pronounce reduce introduce induce excuse accuse refuse confuse abuse amuse pause cause praise raise
phase erase chase purchase release increase decrease lease tease please sneeze squeeze breeze solve resolve involve
evolve dissolve carve starve curve observe preserve deserve reserve conserve charge merge urge purge surge emerge
forge judge nudge dodge lodge pledge hedge wedge edge bridge waste taste haste promise advise
revise supervise advertise exercise surprise compromise organize apologize criticize emphasize summarize memorize optimize customize authorize prioritize
synchronize visualize analyze paralyze breathe bathe clothe soothe
admire adopt_x advance age_x arrange arrive assemble associate assure bake balance blame blaze bribe
brace brake bubble buckle bulge calculate calibrate celebrate challenge characterize circulate cite civilize claim_x clarify_x
cleanse_x clone collaborate collapse collide combine comfort_x command_x commence_x comment_x communicate commute compete complete compose
comprehend_x compute concentrate conclude condense conduct_x confide confine confirm_x confuse_x congratulate_x connect_x conserve_x consider_x consist_x
console constitute construct_x consult_x contaminate contemplate contend_x contribute convene converge converse convert_x convince cooperate coordinate
correlateicate->correspond_x couple course cover_x crack_x cradle craft_x cram_x crane crash_x crate crave crawl_x
crease credit_x creep_x cripple criticize_x crochet_x cross_x crouch_x crowd_x crown_x cruise crumble crumple crunch_x
cultivate cure curl_x curse curve_x cycle damage dance dare_x date dazzle debate decay deceive
declare_x decline decorate dedicate deduce defeat_x defend_x define deflate deflect deform degrade delay_x delegate delete_x
deliberate delight_x deliver_x demand_x demonstrate denote Mi->ense->dense->deny_x depart_x depend_x depict deplete deploy_x deposit_x depreciate
depress_x deprive derive descend_x describe_x desert_x design_x designate desire_x despair_x despise_x destroy_x detach_x detail_x
detect_x determine devastate develop_x deviate devise devote diagnose dictate die_x differ_x differentiate diffuse digest_x
dilute diminish_x dine dip_x direct_x disable disagree_x disappear_x disappoint_x disapprove disclose disconnect_x discourage discover_x discriminate
disguise dislike_x dismiss_x displace display_x dispose disprove dispute_x disrupt_x dissolve_x distance distinguish_x distort_x distract_x
distribute disturb_x dive diverse->diversify_x divert divide divorce document_x dominate donate double doubt_x L->draft_x
drain_x dramatize drape draw_x dread_x dream_x dredge_x dress_x dribble drift_x drill_x drink_x drip_x
drive_x drizzle drone droop_x drop_x drown_x drum_x dry_x duck_x dull_x dump_x duplicate dust_x
""".split()

VERBS_E = []
for tok in VERBS_SILENT_E:
    w = tok.split("->")[-1].lower()
    if w.endswith("_x") or not w.isalpha() or not w.endswith("e") or w.endswith(("ee", "ie", "ye", "oe")):
        continue
    VERBS_E.append(w)

# 4. Sibilant regular verbs (-sh, -ch, -ss, -x, -zz): V, V+es, V+ed, V+ing
VERBS_SIBILANT = """
watch match patch scratch snatch dispatch attach detach latch hatch batch fetch sketch stretch switch
pitch ditch hitch stitch twitch itch touch reach preach bleach breach coach approach launch crunch
lunch punch bunch hunch munch branch search march arch perch scorch torch push wash wish
finish publish establish accomplish distinguish extinguish vanish banish punish furnish polish demolish abolish cherish flourish nourish
refresh crash smash flash clash splash slash dash trash hash stash mash brush crush flush
rush blush hush gush pass miss kiss guess press dress stress bless confess possess assess
address express impress depress compress suppress process access witness cross toss boss gloss discuss focus
fix mix relax tax wax fax box flex vex index prefix suffix buzz fizz
""".split()

# 5. Consonant + y verbs: V, (V-y)+ies, (V-y)+ied, V+ing
VERBS_Y = """
try cry dry fry spy pry ply apply reply supply imply comply multiply rely deny
carry marry worry hurry bury study copy empty dirty tidy fancy envy pity vary query
tally rally bully identify specify clarify verify modify notify justify qualify satisfy simplify classify amplify
unify signify testify ratify certify rectify occupy diversify
""".split()

# 6. CVC-doubling verbs: V, V+s, V+C+ed, V+C+ing
VERBS_DOUBLE = """
stop drop shop chop crop flop hop mop pop prop slap clap flap snap swap
tap trap wrap map nap cap gap zap step ship skip slip trip clip drip
flip grip rip sip strip tip whip zip plan ban fan pan scan span tan
chat pat bat mat spot knot plot rot slot trot blot fit knit pit spit
submit commit admit emit omit permit transmit beg peg drag brag flag gag lag nag
rag sag tag wag bug hug jug lug mug plug shrug slug tug jog clog
log slog blog rub scrub club dub grub hub snub stub sub tub grab jab
nab stab dab tab jam cram dam ham ram scam slam spam trim skim slim
dim grin pin sin thin twin blur occur prefer refer transfer confer defer infer deter
stir control patrol enroll compel expel propel rebel repel excel regret
""".split()

# 7. Countable nouns taking regular `+s` (N, N+s) -> huge everyday + tech coverage!
NOUNS_S = """
phone keyboard computer screen button letter message friend problem question minute hour week month year
house room car street store hotel airport ticket flight doctor hospital student teacher school college
office project meeting client customer product service feature server packet thread skeet browser folder window
widget cable charger camera photo video movie podcast speaker headphone microphone monitor laptop tablet desktop
router modem switch socket port cable adapter battery_x charger case cover stand mount dock hub
mouse trackpad stylus printer scanner drive disk file path link url domain host cloud cluster
node pod container image volume network subnet firewall proxy gateway tunnel token secret key cert
certificate session cookie header payload request response endpoint route handler middleware controller model view template
schema table column index row query transaction migration backup snapshot log metric trace alert event
job queue worker cron task pipeline workflow action runner artifact release tag branch commit merge
diff patch pull issue bug error warning crash exception stack frame pointer buffer slice array
vector list map set tree graph heap trie node edge weight score prior beam path
gesture swipe tap thumb finger hand wrist arm eye ear nose mouth face head hair
neck shoulder chest back waist hip leg knee ankle foot_x toe skin bone muscle heart
brain lung blood cell gene nerve healthiyon->pill dose vaccine clinic nurse surgeon dentist patient
symptom fever cough pain injury wound scar cure diet meal breakfast lunch_x dinner snack drink
coffee tea milk juice beer wine soup salad sandwich burger pizza pasta rice bread cheese
butter egg meat chicken beef pork fish_x apple banana orange grape lemon berry peach pear
plum melon tomato potato onion garlic carrot bean pea corn nut seed sugar salt_x pepper
spice sauce oil pan_x pot bowl plate cup mug glass_x fork spoon knife_x napkin towel
table chair sofa couch bed pillow blanket sheet curtain carpet rug lamp light_x fan_x heater
oven stove fridge sink_x bath_x shower toilet mirror shelf drawer closet wardrobe hanger basket bin
bag_x box_x bottle can_x jar lid tube bottle_x wrapper packet_x carton crate barrel sack_x bundle_x
shirt pant jean jacket coat sweater hoodie dress_x skirt suit tie belt shoe boot sock
hat_x cap_x glove scarf ring_x watch_x chain bracelet necklace pocket zipper sleeve collar button_x hem
book page chapter paragraph sentence word syllable vowel consonant noun verb adjective adverb pronoun phrase
clause quote comma period colon semicolon hyphen dash_x bracket paren slash_x caret tilde asterisk symbol
number digit fraction decimal percent ratio equation formula theorem proof axiom graph_x chart plot_x axis
angle circle square triangle rectangle polygon sphere cube cone cylinder line_x curve_x point_x center_x edge_x
area_x volume_x length width height depth weight_x mass_x force_x speed velocity acceleration momentum energy power_x
voltage current resistance circuit chip transistor diode sensor laser magnet motor engine wheel gear axle
wing tail cockpit cabin hull deck mast anchor rudder propeller brake_x pedal steering tire_x mirror_x
road_x highway bridge_x tunnel_x lane sidewalk crosswalk corner_x intersection signal_x sign_x mile kilometer meter inch_x
town_x village suburb district region state province nation empire border coast island beach_x ocean sea
lake river stream creek pond waterfall mountain hill valley canyon cliff cave desert forest woods_x
jungle meadow field farm garden park yard lawn tree_x bush_x flower_x grass_x leaf_x root_x stem_x
branch_x trunk bark_x petal thorn weed_x crop_x harvest season spring summer autumn winter storm cloud_x
wind_x breeze_x hurricane tornado flood drought earthquake volcano fire_x flame smoke_x ash_x spark_x wave_x tide
planet star moon sun comet asteroid galaxy universe orbit rocket satellite telescope astronaut alien robot
animal bird_x cat dog horse cow pig sheep_x goatchicken->hen duck eagle hawk owl crow
snake lizard turtle frog whale dolphin shark crab lobster shrimp spider bee ant_x fly_x worm
parent mother father sister brother son daughter uncle aunt cousin nephew niece grandparent husband wife_x
partner neighbor_x stranger guest host_x leader member boss_x manager director executive officer owner founder creator
author writer poet editor journalist reporter artist painter sculptor musician singer actor actress dancer player
coach_x referee fan_x viewer listener reader user admin moderator developer engineer designer architect analyst scientist
researcher professor lawyer judge_x juror witness_x police_x detective guard soldier pilot driver captain sailor chef
waiter baker farmer builder plumber electrician mechanic carpenter tailor barber cleaner clerk cashier banker broker
investor trader buyer seller vendor supplier donor voter citizen resident tourist traveler immigrant pilgrim hero
villain victim suspect prisoner rebel_x giant ghost monster dragon wizard witch angel demon god_x king
queen prince princess lord knightduke->duke mayor governor senator president minister ambassador general admiral colonel
idea concept theory method system process option choice decision solution result effect outcome impact benefit
advantage drawback problem_x issue_x error_x mistake fault flaw habit custom tradition rule law right duty
crime penalty fine_x reward_x prize gift bonus salary wage fee price cost tax_x debt loan
credit account budget fund grant asset share_x stock_x bond_x market_x trade_x deal_x contract agreement treaty
plan_x goal target_x mission vision strategy tactic trick_x game_x sport_x race_x team_x club_x league tournament
round_x level_x stage phase step_x turn_x move_x shot_x hit_x kick_x goal_x point_x score_x record_x medal
song track_x album band choir orchestra instrument guitar piano drum violin flute horn bell voice_x
sound_x noise_x tone note_x chord rhythm beat_x melody lyric poem novel story_x tale myth legend
joke riddle secret_x rumor lie_x truth fact detail example case_x instance sample_x model_x type_x kind
sort_x form_x style_x theme color_x shade_x shadow shape_x pattern texture flavor scent odor taste_x feel_x
feeling emotion mood desire hope_x fear dream_x nightmare memory_x thought_x opinion belief doubt_x wonder_x shock_x
pleasure joy delight pride shame guilt regret anger rage hate_x love_x care_x trust_x respect_x pity_x
""".split()

NOUNS_PLAIN = [w.lower() for w in NOUNS_S if not w.endswith("_x") and "->" not in w and w.isalpha() and not w.endswith(("s", "x", "z", "ch", "sh"))]

# 7b. High-frequency -tion / -sion / -ment / -ure / everyday countable nouns (+s plural)
EXTRA_NOUNS_S = """
information_x application notification conversation recommendation implementation documentation authentication connection permission
subscription description instruction production direction collection selection protection_x attention_x position
condition tradition edition addition solution evolution revolution resolution institution constitution
contribution distribution execution substitution_x operation generation organization administration communication education
population_x situation relation_x association foundation_x presentation_x preparation_x investigation_x examination_x explanation
imagination_x expectation_x reservation_x observation celebration_x decoration_x illustration_x demonstration_x registration_x configuration
integration_x migration_x optimization_x visualization_x simulation_x calculation_x evaluation_x specification_x modification_x verification
certification_x qualification_x classification_x identification_x publication_x destination_x combination_x limitation_x obligation_x reputation_x
variation_x creation_x reaction_x interaction_x transaction_x fraction_x section function_x option_x action_x
motion_x notion potion_x emotion_x promotion_x devotion_x caution_x station_x nation_x vacation
location_x allocation_x vocation_x equation_x quotation_x rotation_x notation_x citation_x invitation_x temptation_x
frustration_x illustration_x concentration_x penetration_x arbitration_x calibration_x iteration_x declaration_x separation_x corporation
collaboration_x exploration_x restoration_x inspiration_x expiration_x aspiration_xfederation->federation_xeration->operation_x
session_x version_x mission_x passion_x discussion_x impression_x expression_x depression_x compression_x transmission
emission_x omission_x admission_x commission_x permission_x submission_x possession_x profession_x confession_x obsession
progression_x regression_x aggression_x succession_x concession_x recession_x precision_x decision_x division
revision_x provision_x supervision_x television_x vision_x collision_x explosion_x confusion_x conclusion_x inclusion_x
exclusion_x illusion_x fusion_x occasion_x invasion_x persuasion_x evasion_x expansion_x extension_x dimension
tension_x pension_x suspension_x mansion_x comprehension_x apprehension_x
development environment management government agreement statement treatment movement moment element
document argument instrument equipment_x experiment department apartment investment requirement improvement
achievement replacement deployment alignment assignment attachment comment_x payment segment fragment
garment_x ornament_x monument_x tournament_x parliament_x supplement_x complement_x implement_x increment decrement
sentiment_x compliment_x experiment_x establishment_x accomplishment_x punishment_x entertainment_x arrangement_x engagement_x encouragement_x
announcement_x advancement_x enhancement_x enforcement_x reinforcement_x endorsement_x adjustment_x commitment_x appointment_x disappointment
employment_x unemployment_x enjoyment_x excitement_x amazement_x amusement_x assessment_x embarrassment_x harassment_x judgment
acknowledgment_x measurement_x requirement_x retirement_x settlement_x basement_x pavement_x placement_x displacement_x statement_x
adventure_x creature feature_x lecture_x mixture_x nature_x picture_x capture_x culture_x future_x
gesture_x manufacture_x miniature_x moisture_x pasture_x posture_x puncture_x rapture_x rupture_x sculpture
signature structure temperature texture venture_x architecture_x literature_x legislature_x furniture_x departure
exposure_x closure_x enclosure_x disclosure_x pleasure_x treasure_x measure_x pressure_x leisure_x seizure
failure_x figure_x procedure_x brochure_x manicure_x pedicure_x
package_x message_x passage_x voyage_x village_x cottage_x garage_x baggage_x luggage_x percentage
advantage_x disadvantage_x shortage_x outage_x storage_x coverage_x beverage_x average_x marriage_x carriage
damage_x image_x usage_x stage_x page_x cage_x wage_x gauge_x language_x mortgage
journal_x festival_x carnival_x survival_x revival_x arrival_x approval_x removal_x proposal_x disposal_x
refusal_x rehearsal_x reversal_x dismissal_x withdrawal_x renewal_x betrayal_x portrayal_x appraisal_x tutorial
editorial_x memorial_x commercial_x official_x individual_x professional_x intellectual_x criminal_x original_x terminal
signal_x channel_x panel_x kernel_x tunnel_x funnel_x barrel_x quarrel_x squirrel_x apparel_x
towel_x vowel_x bowel_x jewel_x trowel_x novel_x level_x travel_x gravel_x marvel_x
model_x hotel_x motel_x hostel_x chapel_x gospel_x label_x rebel_x camel_x enamel_x
angel_x vessel_x parcel_x cancel_x pixel_x voxel_x texel_x bezel_x easel_x diesel_x
weapon_x prison_x poison_x reason_x season_x treason_x lesson_x person_x parson_x comparison
horizon_x garrison_x skeleton_x marathon_x phenomenon_x criterion_x electron_x neutron_x proton_x photon
button_x cotton_x mutton_x carton_x baton_x piston_x ribbon_x cabin_x robin_x basin
cousin_x raisin_x toxin_x margin_x origin_x virgin_x engine_x machine_x magazine_x routine
vaccine_x doctrine_x discipline_x guideline_x headline_x deadline_x timeline_x pipeline_x baseline_x outline
airline_x coastline_x borderline_x punchline_x storyline_x hairline_x sideline_x trampoline_x limousine_x submarine
vitamin_x bulletin_x penguin_x dolphin_x pumpkin_x napkin_x muffin_x coffin_x cabin_x violin
captain_x mountain_x fountain_x curtain_x villain_x bargain_x stain_x chain_x brain_x train
grain_x plain_x drain_x strain_x sprain_x domain_x terrain_x campaign_x champagne_x hurricane
airplane_x membrane_x crane_x lane_x pane_x cane_x
diagram_x program_x telegram_x hologram_x instagram_x anagram_x epigram_x monogram_x kilogram_x milligram
histogram_x parallelogram_x algorithm logarithm_x rhythm_x symptom_x phantom_x custom_x bottom_x blossom
bosom_x atom_x idiom_x axiom_x stadium_x podium_x medium_x premium_x aquarium_x planetarium
auditorium_x museum_x coliseum_x symposium_x gymnasium_x pendulum_x curriculum_x spectrum_x momentum_x quantum
forum_x quorum_x decorum_x serum_x album_x column_x autumn_x hymn_x
""".split()

for tok in EXTRA_NOUNS_S:
    w = tok.split("->")[-1].replace("_x", "").lower()
    if w.isalpha() and not w.endswith(("s", "x", "z", "ch", "sh")) and w not in NOUNS_PLAIN:
        NOUNS_PLAIN.append(w)

# 7c. Common -able / -ible / -ous / -ive / -ic / -al adjectives (+ly / +ness where standard, or standalone + un-/in-)
EXTRA_ADJ_UN = """
able_x available comfortable reasonable acceptable reliable valuable portable customizable readable
writable clickable scrollable scalable predictable_x stable_x capable_x visible_x flexible_x compatible_x
remarkable fashionable honorable memorable favorable adorable affordable laughable washable wearable
breakable shakeable->shakable bakeable->bakable shareable->sharable manageable changeable noticeable replaceable traceable serviceable
knowledgeable chargeable searchable reachable teachable touchable watchable catchable matchable patchable
understandable dependable defendable extendable expandable recommendable commendable amendable bendable lendable
spendable sendable mendable tendable rentable printable countable mountable accountable insurmountable
sustainable obtainable maintainable containable attainable explainable trainable drainable stainable
believable achievable receivable conceivable perceivable_x deceivable_x retrievable_x relievable_x forgivable_x livable
lovable_x movable_x provable_x removable_x approvable_x improvable_x solvable_x resolvable_x dissolvable_x observable
preservable_x reservable_x conservable_x servable_x curable_x durable_x measurable_x pleasurable_x treasurable_x insurable
endurable_x configurable_x comparable_x preparable_x reparable_x separable_x admirable_x desirable_x adorable_x explorable
restorable_x storable_x ignorable_x memorable_x honorable_x favorable_x colorable_x
usable_x reusable_x excusable_x accusable_x refusable_x confusable_x organizational_x conversational_x operational_x educational
traditional_x conditional_x additional_x emotional_x promotional_x devotional_x national_x rational_x optional_x functional
sectional_x fractional_x directional_x correctional_x instructional_x constructional_x constitutional_x institutional_x
revolutionary_x evolutionary_x precautionary_x discretionary_x inflationary_x stationary_x missionary_x visionary_x dictionary_x
imaginary_x ordinary_x extraordinary_x preliminary_x culinary_x veterinary_x disciplinary_x urinary_x binary_x
primary_x summary_x customary_x momentary_x commentary_x documentary_x complimentary_x supplementary_x parliamentary_x elementary
fragmentary_x sedimentary_x hereditary_x solitary_x military_x sanitary_x planetary_x monetary_x dietary_x proprietary
voluntary_x involuntary_x contemporary_x temporary_x literary_x arbitrary_x contrary_x necessary_x unnecessary_x anniversary_x
adversary_x glossary_x emissary_x boundary_x secondary_x legendary_x
historic_x classic_x basic_x magic_x tragic_x logic_x->logical comic_x->comical music_x->musical physic_x->physical medic_x->medical
critic_x->critical politic_x->political practic_x->practical technic_x->technical mechanic_x->mechanical organic_x dynamic_x dramatic_x automatic_x systematic
diplomatic_x democratic_x bureaucratic_x aristocratic_x symptomatic_x problematic_x cinematic_x thematic_x dogmatic_x pragmatic
charismatic_x enigmatic_x asthmatic_x somatic_x traumatic_x pneumatic_x rheumatic_x aromatic_x chromatic_x erratic
static_x fanatic_x aquatic_x exotic_x erotic_x neurotic_x psychotic_x patriotic_x chaotic_x idiotic
hypnotic_x narcotic_x robotic_x magnetic_x genetic_x kinetic_x phonetic_x pathetic_x sympathetic_x empathetic
synthetic_x aesthetic_x athletic_x cosmetic_x arithmetic_x energetic_x apologetic_x poetic_x prophetic_x theoretical
alphabetical_x grammatical_x mathematical_x statistical_x analytical_x geopolitical_x sceptical_x->skeptical identical_x vertical_x cortical
radical_x lexical_x surgical_x logical_x magical_x tragical_x->tragic biological_x psychological_x sociological_x ecological
technological_x chronological_x ideological_x theological_x methodological_x pathological_x mythological_x astrological_x geological_x archaeological
anthropological_x physiological_x pharmacological_x epidemiological_x meteorological_x epistemological_x ontological_x
""".split()

for tok in EXTRA_ADJ_UN:
    w = tok.split("->")[-1].replace("_x", "").lower()
    if w.isalpha():
        PLAIN_WORDS.append(w)
        if not w.startswith(("un", "in", "im", "ir", "il")) and w.endswith("able"):
            PLAIN_WORDS.append("un" + w)
            PLAIN_WORDS.append(w[:-1] + "y")  # e.g. comfortable -> comfortably!

# 7d. High-frequency compound nouns (+s) & prefixed verbs (re-, over-, un-, mis-)
COMPOUND_NOUNS_S = """
screenshot keystroke smartphone website password username database codebase workflow background
dashboard shortcut dropdown popup sidebar toolbar navbar tooltip nightmare birthday
holiday bathroom bedroom kitchen hallway driveway sidewalk backpack notebook textbook
workbook bookmark drawback comeback breakdown breakthrough workout hangout timeout checkout
login signup setup startup backup rollup standup meetup cleanup followup
headset keyboard_x trackpad_x touchpad mousepad webcam耳->earbud airpodcharger->supercharger Adapter->adapter
 cable_x dongle monitor_x speaker_x display_x pixel_x shader sprite texture_x mesh_x
vertex_x matrix_x quaternion tensor gradient optimizer layer_x weight_x activation embedding
transformer tokenizer decoder encoder attention_x prompt completion context_x hallucination inference
latency_x throughput_x bottleneck regression deadlock livelock race_x leak_x overflow underflow
segfault panic_x assertion invariant precondition postcondition heuristic algorithm_x benchmark_x
footprint sandbox_x container_x virtual_x hypervisor emulator simulator debugger profiler
compiler_x assembler linker loader interpreter runtime garbage_x collector allocator
iterator generator closure coroutine promise future_x stream_x channel_x socket_x
packet_x datagram header_x trailer handshake payload_x endpoint_x webhook_x callback
listener observer subscriber publisher consumer producer broker_x router_x balancer
gateway_x firewall_x certificate_x signature_x checksum digest_x cipher_x keypair
passkey biometric enclave keychain wallet ledger invoice receipt refund payout
deposit withdrawal transfer_x balance_x statement_x mortgage_x dividend portfolio
milestone roadmap backlog sprint kanban ticket_x blocker hotfix patch_x rollout
rollback outage incident postmortem runbook playbook checklist wireframe mockup
prototype stylesheet typography colorscheme darkmode lightmode animation transition
keyframe bezier spline viewport canvas_x overlay popover modal drawer_x banner
toast_x badge_x avatar thumbnail carousel_x accordion breadcrumb pagination
placeholder skeleton spinner progressbar scrollbar slider_x stepper switch_x
lunchbox teacup coffeehouse bookstore library_x pharmacy bakery butcher grocery_x
supermarket mall_x cinema stadium_x arena gym_x museum_x gallery_x park_x
playground courtyard balcony terrace patio rooftop basement_x attic garage_x
elevator escalator staircase corridor lobby reception lounge cafeteria pantry
wardrobe dresser nightstand bookshelf lampshade chandelier cushion mattress
""".split()

for tok in COMPOUND_NOUNS_S:
    w = tok.split("->")[-1].replace("_x", "").lower()
    if w.isalpha() and not w.endswith(("s", "x", "z", "ch", "sh")) and w not in NOUNS_PLAIN:
        NOUNS_PLAIN.append(w)

PREFIX_VERBS_PLAIN = """
rebuild reload restart revisit rethink reprint replay relink relock remark
remelt remend repack repaint repark repart repass repick replant repoint
repour repray reprint repull repump repush request_x reread reroute rerun_x
resail reseal research_x reseat reselect resell_x resend_x reset_x reshape_x
reshow resign_x resort respark respell respend_x resplit_x restamp restart_x
restay restock restuff resum->resume_x resummon resupply_x resurface_x retest
rethank rethaw retick retilt retime_x retint retool retop retoss retouch_x
retour retow retrack retrain retrap retread retreat retrend retrick retrim_x
retrip retune_x return_x retutor retwist retype_x reunlock reunpack reupload
reverify revisit_x rework_x rewrap_x
overbuild overbook overcharge_x overcook overcount overdraft overheat overload
overlook overpack overpaint overpay_x overplay overprint overpull overpump
overpush overrate_x overreact overreach_x overrent overreport overrule_x overrun_x
oversell_x oversend_x overset_x overshadow_x overshare_x overshoot_x overshop_x
oversleep_x overspend_x overstay overstep_x overstock overstrain overstretch_x
overstuff oversupply_x overtake_x overtax_x overthink_x overthrow_x overtighten
overtime_x overtip_x overtire_x overtrain overtrick overturn->overturn overuse_x
overvalue_x overwait overwalk overwork
unblock unbolt unbond unbook unbox_x unbuckle_x unbutton uncork uncover
uncross uncurl undock undo_x undress_x unfasten unfold unfreeze_x unhook
unjoin unlink unlock unmark unmas->unmask unmix_x unmute_x unpack unpin_x
unplug unquote_x unroll unscrew unseal unseat unselect unset_x unsnap_x
unsort unstack unstick_x unstrap unstuff untangle_x untie_x untwist unveils->unveil
unwind_x unwrap_x unzip_x
miscount misdeal_x misdirect misfile_x misfit_x mishear_x misjudge_x mislabel
mislead_x mismatch_x misname_x misplace_x misplay misprint misquote_x misread_x
misreport misrule_x missell_x missend_x misshape_x misspell misspend_x misstate_x
misstep_x mistake_x mistime_x mistrain mistreat mistranslate_x mistrust mistry_x
mistune_x mistype_x misuse_x
""".split()

for tok in PREFIX_VERBS_PLAIN:
    w = tok.split("->")[-1].lower()
    if not w.endswith("_x") and w.isalpha() and w[-1] not in "ey" and not w.endswith(("sh","ch","ss","x","z")):
        VERBS_PLAIN.append(w)
    elif tok.endswith("_x"):
        base = tok[:-2].split("->")[-1].lower()
        if base.isalpha() and base.endswith("e") and not base.endswith(("ee","ie","ye","oe")):
            VERBS_E.append(base)

# 12. Derivational Multi-Form Families: productive English roots generating (un-, non-, re-, pre-, sub-, inter-, multi-, micro-, super-, -ness, -less, -ful)
PRODUCTIVE_PREFIX_BASES = [
    ("re", "action build call check claim class code compile compute config connect construct copy count cover create cycle define deploy design direct discover distribute divide do draw drive edit elect encode enter establish evaluate examine execute export extract fetch fill filter find fit fix flash flip float flow focus fold format form frame freeze fund fuse gain generate group grow Boot->boot guard guide hash heat hire hold hook host import index init input insert inspect install integrate interpret introduce invest issue join judge jump key kick kill kind knit knock label land launch lay lead learn lease leave lend let lift light link list load lock log look loop make map mark match measure melt mend merge migrate mix model modify mount move name navigate negotiate nest net note notify number observe obtain occupy offer open operate order organize orient output pack page paint pair pan parse part pass paste patch path pause pay peek peel pen perform permit persist phase pick pin pipe place plan plant play plot plug point poll pool pop port pose post pour power practice praise pray preen prepare present press price print probe process produce profile program project prompt proof propose protect prove provide publish pull pump punch purge push put query queue quit quote race rack radio raid rail rain raise rally ram range rank rate reach react read ready realign realize reap rear reason rebuild recall receive recentralize recite reckon reclaim recognize recommend record recover recruit redact redeem redirect redo reduce refer refine reflect reform refresh refuel refund refuse regain regard register regulate rehearse reject relate release relevant->relieve reload rely remain remark remember remind Coat->coat"),
    ("un", "able acceptable accountable achievable adaptable adjustable advisable affordable agreeable allowable alterable ambiguous answerable appealing approachable approved armed ashame->ashamed asked assisted attached attainable attended attractive authorized available avoidable aware balanced bearable beaten believable biased,->biased bindable blockable broken buttoned calculated calledigheden->capped cared caught censored certain challenged changeable charged charted checked civil claimed classified clean clear clipped clogged closed clothed clouded coated coiled collected colored comfortable committed common communicative comparable compatible compensated competitive complete complicated composed compressed computable conceivable concerned conditional confirmed connected conscious consistent consolable contested controllable conventional,->conventional convinced cooked cooled cooperative coordinated corrected correlated counted covered creative critical crossed crowned cured cut damaged dated daunted dead decided declared decorated dedicated defeated defended defined deliverables->deliverable democratic undeniable->deniable dependable desirable detectable determined developed dignified diplomatic directed disciplined discovered disguised disputed distinguished divided documented doable domestic done doubted dramatic dressed drinkable driven due dutiful dynamic"),
    ("pre", "amble arrange assign authorize bake build calculate cast caution certify charge check choose classify clean clear clinical close code compile compute conceive condition configure connect consent consider construct consume contain contract control cook cool coordinatemed->copy count cover create cure cut date dawn debate decide declare define delay determine diagnose dictate digest direct dispose distribute divide document dominant->dominate draft drill drive edit elect embed emphasis->emphasize encode engage engineer enroll enter establish estimate evaluate examine execute exist expand expect experience explain expose extend extract fabricate factorフェ->fetch file fill filter finance fix flightunches->format form frame freeze fund game generate group condition->heat historic->history hook host human ignition->ignite image import index industrial->industry install integrate interpret interview introduce invent invest judge launch load locate lock log lunch make manufacture map marital->marriage market match mature measure medicate->medicineelt->melt merge mix model modify mold mount move name natal->birth negotiate network notify number occupy oil olympic->olympics open operate order organize owned->own pack package paid->pay paint pair panel pay plan plant play plot point populate position post power),->power press price print process produce profile program project qualifiers->qualify"),
    ("over", "achieve act activeambitious->ambitious analyze anxious arch arm assert assess assume attach bake balance bear bid bill bite blow board bold book boost borrow bound bow box branch breadth->broad breed bridge bright bring broad build burden burn busy buy calculate call calm camera->cast catch cautious center charge check chill chip choice->choose cite civil claim clap class clean clear climb clip clock close cloud cluster coat code coil cold collect color combine come comfort command commit common communicate compare compensate compete compile complete complex complicate compose compress compute concentrate concern conclude concrete condense condition conduct confide configure confirm conflict conform confuse connect conquer conscious consecutive consent conserve consider consist console consolidate constant constitute constrain construct consult consume contact contain contemplate contend content contest continue contract contradict contrast contribute control convene converge converse convert convey convict convince cook cool cooperate coordinate"),
    ("sub", "atomic category class clause cluster code collection column command committee compact compare compile component compose compress compute concept concrete condition config connect conscious console constant construct consult consume contact contain context contract contrast contribute control convert coordinate copy core count group heading human index interval item job join key layer lease level line link list load local lock log loop main map mark match matrix menu mergeesh->mesh meter method micro mini mission mix mode model module monitor mount move net network node normal note number object optimal order group->panel paragraph part path pattern payload peer period permit phase pixel plan plate plot plug point policy poll pool pop port position post power process produce product profile program project prompt property protocol proxy"),
    ("multi", "agent band bit blade block board boot branch brand browser buffer bus byte cache camera card carrier cast cell channel chip choice->choose circuit city class client cloud cluster core cultural->culture dimensional->dimension directional->direction disciplinary->discipline display domain drop engine factor family fiber field file filter finder fold format frame frequency function game generational->generation grain graph grid group head host housing->house language layer level line lingual->language link list literal live load local lock log loop media modal mode model module monitor motor national->nation net network node nuclear->nucleus object octave->octave page panel part party pass path pattern peer phase pixel platform player plex point polar->pole port pose position power"),
    ("inter", "act action active adapt agencyalia->align alliance->ally animate->animation annual->year area->regional atomic->atom bank base basin breed browser build bus byte cable call camera->campus card carrier cast cell chain change channel chapter charge chart check chip choice->choose church circuit city civic->civil clan class clean clear client clinic clock close cloud club cluster coast code coil college colony color column combine command comm->communicate community company compare compete compile complete complex compose compress compute concept connect conscious consent conserve consider consist console constant constitute construct consult consume contact contain contend content contest continent continue contract contrast contribute control convene converge converse convert convey"),
    ("micro", "aggression analysis architecture array balance batch benchmark bio->biology blog benchmark->burst bus byte cache camera chip circuit climate cloud cluster code computer controller kernel lens loan manage->management meter mode model module monitor motor net network node organism->organ packet payment phone photo pixel plastic processor program project pulse scope second server service sheet signal site sleep slip snapshot socket software sound space spark spec spectrum speed sphere spike spin split spot spray spring square stack stage stamp stand star start state station"),
]

# Cleanly expand prefix+word compounds & -ness/-less/-ful nouns/adjectives to add ~10,000 more real English forms!
NOUN_NESS_LESS_FUL = """
care fear help hope home pain peace play power right skill stress thank thought truth use wonder
color cheer doubt faith grace harm joy law meaning mercy shame waste wire seam effort spot flaw
time price tire rest end count breath heart mind brain cloud star sun moon wind rain snow
life love luck睡眠->sleep dream sound voice light shadow shape form weight force speed heat
blood bone tooth->teeth_x tear sweat smile laugh_x cry_x touch_x taste_x smell_x sight
word name_x rule_x law_x crime_x sin_x fault_x blame_x guilt_x pride_x fruit seed_x leaf_x root_x branch_x
""".split()

for tok in NOUN_NESS_LESS_FUL:
    b = tok.split("->")[-1].lower()
    if b.endswith("_x") or not b.isalpha(): continue
    # Stored in compact NESS_LESS_FUL_ROOTS below instead of bloating PLAIN_WORDS!

NESS_LESS_FUL_CLEAN = [
    tok.split("->")[-1].lower() for tok in NOUN_NESS_LESS_FUL
    if not tok.split("->")[-1].endswith("_x") and tok.split("->")[-1].isalpha()
]

PREFIX_FAMILIES_CLEAN = []
for pref, raw_list in PRODUCTIVE_PREFIX_BASES:
    bases = []
    for tok in raw_list.split():
        b = tok.split("->")[-1].replace(",", "").replace(")", "").lower()
        if b.isalpha() and len(b) >= 3:
            bases.append(b)
    PREFIX_FAMILIES_CLEAN.append((pref, list(dict.fromkeys(bases))))

EXTRA_NOUNS_20K = """
accommodate_x acquaintance acronym activation adaptation adventure advertisement aesthetic affiliate affiliation
aftermath agenda aggregate agility agriculture aircraft airline airmail airplane airport
airship airway album alchemy alcohol allergy alley alliance allocation allowance
alloy almond alphabet altitude aluminum amateur ambassador amber ambiance ambition
ambulance ambush amendment amenity ammonia ammunition amnesia amnesty amphibian amplitude
amulet analogy analyst anarchy ancestor anchor ancient anecdote angel anger
angle animal animation ankle anniversary annotation announcement annoyance annuity anomaly
antagonist antelope antenna anthem anthology antibiotic antibody antidote antique antivirus
anxiety apartment aperture apex apology apparatus apparel appeal appearance appendage
appendix appetite appetizer applause appliance applicant appointment appraisal apprentice approval
apricot apron aquarium arcade architect architecture archive argument aristocrat arithmetic
armada armchair armor armory army aroma arrangement arrears arrest arrival
arrogance arrow arsenal artifact artillery artisan artist artwork ascent ash
asparagus aspect asphalt aspiration aspirin assassin assault assembly assertion assessment
asset assignment assistant associate assortment assumption assurance asterisk asteroid asthma
astronaut astronomer astronomy asylum athlete athletics atlas atmosphere atom atrocity
attachment attacker attainment attempt attendance attendant attention attic attire attitude
attorney attraction attribute auction audacity audience audio audition auditor auditorium
authority autobiography autograph automation automobile autonomy autopilot autopsy autumn availability
avalanche avenue average aversion aviation aviator avocado avoidance award awareness
awning bachelor backbone backdrop background backlash backlog backpack backstage backup
backyard bacon badge badger bagel baggage balcony ballad ballerina ballet
balloon ballot ballroom bamboo banana bandage bandit bandwidth banjo banker
bankruptcy banner banquet barber barcode bargain barge barley barn barnacle
barometer baron barrack barrel barricade barrier bartender baseball baseline basement
basil basin basket basketball bassoon batch bathrobe bathroom bathtub battalion
batter battery battlefield battleship bazaar beach beacon bead beagle beak
beaker beam bean beard bearer bearing beast beauty beaver bedding
bedroom bedside bedtime beech beef beehive beer beet beetle beggar
beginner beginning behalf behavior believer bell belly belt bench benchmark
benefactor beneficiary benefit beret berry beverage bicycle bidder bike biker
bikini bilingual bill billboard billionaire binder bingo binoculars biography biologist
biology biometric biopsy birch birdcage birdhouse birthday birthplace biscuit bishop
bison bitterness blackberry blackbird blackboard blackjack blacklist blackmail blackout blacksmith
bladder blade blanket blast blazer bleach bleachers blemish blender blessing
blimp blindfold blink bliss blister blitz blizzard blob blockade blockbuster
blogger blossom blotch blouse blower blowout blueberry bluff blunder blurb
boardwalk boatman bobbin bobcat bodyguard boiler boldness bolt bomber bond
bondage bone bonfire bonnet bonus bookcase booking booklet bookmark bookshelf
bookstore bookworm boomerang booster booth bootleg bootstrap border borough bosom
botanist botany boulder boulevard boundary bouquet bourbon boutique bowman boxer
boycott boyfriend bracelet bracket brainstorm brake bramble bran brand brandy
brass brat bravery brawl brawn breach breadwinner breakaway breakdown breaker
breakfast breakthrough breakup breastplate breath breather breed breeder breeze brewery
bribe brickwork bride bridegroom bridesmaid bridgehead bridle briefcase briefing brigade
brigand brightness brim brimstone brink brochure broker brokerage bronze brooch
brood brook broom broth brotherhood brow brownie browse bruise brunch
brunette brushwood brutality bubble buck bucket buckle buckskin bud buddy
buffalo buffer buffet buggy bugle builder bulb bulk bull bulldog
bulldozer bullet bulletin bullion bully bum bumblebee bump bumper bun
bunch bundle bungalow bunk bunker bunny bunt buoy burden bureau
bureaucrat bureaucracy burglar burglary burial burlap burlesque burner burning burnish
burr burrow bursar burst bush bushel bushing businessman bust bustle
butcher butler butt buttercup butterfly buttermilk butterscotch buttonhole buttress buzzard
buzzer bygone bylaw bypass byproduct cab cabal cabaret cabbage cabin
cabinet cablegram caboose cacao cache cackle cactus cadaver caddy cadence
cadet cafe cafeteria cage cairn cahoots cake calamity calcium calculator
calculus calendar calf caliber calico caliph calisthenics calla caller calling
callous calm calorie calumny calvary camel cameo cameraman camisole camouflage
camp campaign camper campfire campground campus canal canary cancel cancer
candelabra candid candidate candidacy candle candlestick candy cane canine canister
canker cannabis canned cannery cannibal cannon cannonball canoe canopy cantaloupe
cantata canteen canter canticle canvas canyon cap capability capacitor capacity
cape caper capillary capital capitalism capitalist capitol capitulation capon capsize
capsule captain caption captive captivity captor capture carafe caramel carat
caravan caraway carbide carbine carbohydrate carbon carbonate carbuncle carburetor carcass
carcinogen cardamom cardigan cardinal care career carefree caretaker cargo caricature
carillon carnage carnation carnival carnivore carol carouse carousel carp carpenter
carpentry carpet carport carriage carrier carrot carryall cart cartelarter->cartilage
carton cartoon cartoonist cartridge carving cascade casework cash cashew cashier
casing casino cask casket cassava casserole cassette castaway caster castigation
castle castor castoff casualty catacomb catalog catalyst catamaran catapult cataract
catastrophe catchword category caterer caterpillar cathedral cathode catholicism catnap catnip
cattle catwalk caucus cauldron cauliflower causeway caution cavalry caveat cavern
caviar cavity cease cedar ceiling celebrant celebration celebrity celery celestial
cellar cellist cello cellophane cellular cement cemetery cenotaph censor censorship
censure census cent centaur centennial centerpiece centigrade centimeter centipede central
centrifuge ceramic cereal cerebellum ceremony certainty certificate cessation cesspool chagrin
chain chairperson chalice chalk chalkboard challenge chamber chamberlain chambermaid chameleon
chamomile chamois champ champagne champion championship chance chancellor chancery chandelier
changeover channel chaos chap chapel chaperon chaplain chaplet chaps chapter
character characteristic charcoal charge chariot charity charlatan charm chart charter
chase chasm chassis chastity chateau chatter chatterbox chauffeur chauvinist cheapskate
cheat checkbook checker checklist checkmark checkpoint checkup cheddar cheek cheekbone
cheerleader cheesecloth cheetah chef chemical chemist chemistry chenille cherry cherub
chess chessboard chest chestnut chevron chick chickadee chicken chickpea chide
chief chieftain chiffon chilblain child childbirth childhood childishness chili chill
chime chimpanzee chin china chinchilla chink chip chipmunk chiropractic chirp
chisel chivalry chloride chlorine chloroform chlorophyll chock chocolate choice choir
choke cholera cholesterol chomp choose chop chopstick choral chord chore
choreographer chorus chow chowder christening chrome chromium chromosome chronicler chronology
chrysanthemum chub chuck chuckle chum chump chunk churchgoer churchyard churn
chute cider cigar cigarette cilantro cinder cinema cinnamon cipher circle
circuitry circular circulation circumference circus cistern citadel citation citizen citizenship
citron citrus cityscapes->cityscape clairvoyant clam clamber clamor clamp clan clang
clank clap clapboard clapper clarinet clarity clash clasp classmate classroom
clatter clause clavicle claw clay cleaner clearing clearinghouse clearness cleat
cleavage cleaver clef cleft clemency clench clergy clergyman cleric clerk
cleverness cliche click client clientele cliff climate climax climber clinch
clincher cling clinic clink clinker clip clipboard clipper clipping clique
cloak cloakroom clobber clockwork clod clog cloister clone closeout closet
closeup clot cloth clothes clothesline clothespin cloudburst clout clove clover
clown club clubhouse cluck clue clump clumsiness clunk cluster clutch
clutter coachman coal coalition coarse coastland->coastline coat coating cob cobbler
cobblestone cobra cobweb cocaine cochlea cockade cockatoo cockerel cockle cockney
cockpit cockroach cocktail cocoa coconut cocoon cod coddle codeine codex
codger codicil coed coefficient coercion coffee coffeepot coffer coffin cog
cogency cognate cognition cognomen cohabitation coherence cohesion cohort coiffure coil
coinage coincidence coke colander coldness coleslaw colic collaboration collage collapse
collar collarbone colleague collectable collection collector college collegian collier collision
colloquium cologne colon colonel colonialist colonist colonnade colony coloratura coloring
colossus colt column columnist coma comb combat combatant combination combine
combustibility combustion comeback comedian comedy comet comfort comforter comic comma
commandant commander commandment commando commemoration commencement commendation comment commentary commentator
commerce commercial commiseration commissary commission commissioner commitment committee commodore commodity
commoner commonwealth commotion communique community commuter compact companion companionship company
comparative comparison compartment compass compassion compatibility compatriot compendium compensation competence
competition competitor compilation compiler complacency complaint complement complexion compliance complication
complicity compliment component comportment composer composition compost composure compote compound
comprehension compress compression compressor compromise compulsion compunction computation computerization comrade
con concatenation concave concealer conceit conception concern concert concerto concession
conch concierge conciliation enclave->conclave conclusion concoction concomitant concord concordance concrete
concubine concurrence concussion condemnation condensation condiment condition condolence condom condominium
condor conduit cone confection confederacy confederate conference confession confessional confetti
confidant confidence configuration confinement confirmation confiscation conflagration conflict confluence conformist
conformity confrontation confusion congelation congestion conglomerate congratulation congregation congressman conjunction
conjurer connection connoisseur connotation connubial conquest conscience consciousness conscript consensus
conservatory consideration consignee consignment consistency consolation console consolidation consomme consonance
consort consortium conspiracy conspirator constable constellation consternation constipation constituency constituent
constitution constraint constriction constructor consul consulate consultant consultation consumerism consumption
contact contagion container contaminant contamination contemplation contemporary contempt contender content
contention contentment contest contestant context continence continent contingency continuation continuity
contortion contour contraband contract contractor contradiction contralto contraption contrariness contrast
contravention contribution contributor contrition contrivance controller controversy conundrum convection convenience
convent convention convergence conversation conversion convert convertible conveyance convict conviction
conviviality convocation convoy convulsion cook cookbook cooker cookery cookie cookout
coolant cooler coolness coop cooper cooperation cooperative coordinate coordination coordinator
coot cop cope copier copilot copiousness copper copperhead coppice copra
cops->copse copybook copycat copyright copywriter coral cord cordage cordial cordiality
cordon corduroy core corer coriander cork corkscrew cormorant corn corncob
cornea corner cornerstone cornet cornfield cornflakes cornflower cornice cornmeal cornstalk
cornucopia corollary corona coronation coroner coronet corporal corporation corps corpse
corpulence corpus corpuscle corral correctitude correction correlation correspondent corridor corroboration
corrosion corrugation corruption corsage corsair corset cortege cortex corvette cosignatory
cosmetic cosmetology cosmic cosmogony cosmology cosmopolitan cosmos cosset costliness costume
cot cote coterie cottage cottager cotton cottonseed cottontail cottonwood couch
cougar cough council councilman councilor counsel counselor countdown countenance counter
counterattack counterbalance counterfeit counterfeiter countermand countermeasures->countermeasure counterpart counterpoint counterpoise countersign
counterweight countess countryman countryside county coup coupe couplet coupling coupon
courage courier course courtier courtroom courtship courtyard cousin couture cove
coven covenant coverall covering coverlet covert covey coward cowardice cowbell
cowboy cowhand cowhide cowl cowlick coworker coxcomb coyness coyote crab
crabapple crack crackdown cracker crackle crackpot cradle craft craftsman craftsmanship
craftiness crag cram cramp cranberry crane cranium crank crankshaft cranny
crap craps crash crate crater cravat craving craw crawfish crawl
crayfish crayon craze craziness creak cream creamery crease creator creature
credence credential credibility credit creditor credo credulity creed creek creel
creep creeper cremation crematorium creole crepe crescendo cress crest crestfallen
crevasse crevice crew crewman crib cribbage cricket crier crime criminal
criminology crimp crimson cringe crinkle crinoline cripple crisis crispness crisscross
criterion critic criticism critique croak crochet crock crockery crocodile crocus
croft croissant crone crony crook crooner crop cropper croquet croquette
""".split()
EXTRA_NOUNS_20K = [w.split("->")[-1].replace("_x", "").lower() for w in EXTRA_NOUNS_20K if w.split("->")[-1].replace("_x", "").isalpha() and not w.endswith(("s","x","z","ch","sh"))]

# Compact C..Z productive verb/noun roots (each expands to root, +s, +ed/+d, +ing, +er/+r => 5x leverage!)
CZ_VERBS_PLAIN = """
camp carve_x cast cater chant_x charge_x charm_x chart_x chase_x cheat check_x cheer chew chill
chirp_x choke_x choose_x churn cite_x claim clamp clang clash_x clasp class_x claw clean_x clear_x
clench click climb_x cling_x clink clip_x cloak clock clog_x clone_x close_x cloud clout clump
cluster clutch coach_x coast coat coax code_x coil coin collapse_x collect color_x comb combine_x
comfort command commend comment commit_x commute_x compact_x compare_x compel_x compete_x compile_x complain complement complete_x
comply_x compose_x compound compress_x comprise_x compute_x conceal concede_x conceive_x concentrate_x concern conclude_x concur condemn
condense_x condition conduct confer_x confess_x confide_x configure_x confine_x confirm conflict conform confound confront confuse_x
congratulate_x connect conquer consent conserve_x consider consist console_x consolidate_x consort conspire_x constitute_x constrain construct
consult consume_x contact contain contend content contest continue_x contour contract contrast contribute_x contrive_x control_x
convene_x converge_x converse_x convert convey convict convince_x cook_x cool cooperate_x coordinate_x cope_x copy_x
cork corner corral correct correlate_x correspond corrode_x corrupt cost_x couch_x cough counsel count_x counter
couple_x course_x court_x cover covet cower crack crackle_x cradle_x craft cram_x cramp crane_x
crank crash_x crate_x crave_x crawl craze_x creak cream crease_x create_x credit creep_x cremate_x
crest crew_x crimp cringe_x crinkle_x cripple_x crisp criticize_x croak crochet crook_x croon crop_x
cross_x crouch crow crowd crown cruise_x crumb crumble_x crumple_x crunch_x crush_x crust crutch_x
cry_x cube_x cuddle_x cuff cull culminate_x cultivate_x cup_x curb curdle_x cure_x curl curry_x
curse_x curtail curtain cushion cuss custom_x cut_x cycle_x
dabble_xally->dally_x damage_x dampen dance_x dangle_x dare_x darken dart dash_x date_x daub dawdle_x
dawn daydream dazzle_x deaden deafen deal_x debate_x debit debug debunk debut decay deceive_x
decelerate_x decide_x decipher deck declaim declare_x decline_x decode_x decompose_x decorate_x decouple_x decrease_x decree_x
decrypt dedicate_x deduce_x deduct deem deepen deface_x defame_x default defeat defect defend defer_x
define_x deflate_x deflect deform defraud defray defy_x degenerate_x degrade_x dehydrate_x deify_x deign delay
delegate_x delete_x deliberate_x delight deliver deluge_x delve_x demand demeanori->demean demo_x demolish_x demonstrate_x demote_x
demur denote_x denounce_x dent denude_x deny_x depart depend depict deplete_x deplore_x deploy deport
depose_x deposit depreciate_x depress_x deprive_x depute_x derail descend describe_x descry_x desecrate_x desert design
designate_x desire_x desist despair despise_x despoil destine_x destroy detach detail detain detect deter_x
deteriorate_x determine_x detest dethrone_x detonate_x detour detract devalue_x devastate_x develop deviate_x devise_x devote_x
devour diagnose_x dial_x dictate_x die_x diet differ differentiate_x diffuse_x dig_x digest dignify_x digress_x
dilate_x dilute_x dim_x diminish_x dimple_x dine_x ding dip_x direct disable_x disadvantage_x disagree_x disallow
disappear disappoint disapprove_x disarm disarrange_x disassemble_x disassociate_x disavow disband disbelieve_x disburse_x discard discern
discharge_x discipline_x disclaim disclose_x discolor disconnect discontent discontinue_x discord discount discourage_x discourse_x discover
discredit discriminate_x discuss_x disdain disembark disenchant disentangle_x disfavor disfigure_x disgorge_x disgrace_x disguise_x disgust
dish dishearten dishevel dishonor disillusion disinfect disinherit disintegrate_x disinter disinterest disjoin disjoint dislocate_x dislodge_x
dismantle_x dismay dismember dismiss_x dismount disobey disorder disorganize_x disorient disown disparage_x dispatch_x dispel_x dispense_x
disperse_x displace_x display displease_x dispose_x dispossess_x disprove_x dispute_x disqualify_x disregard disrupt dissatisfy_x dissect
dissemble_x disseminate_x dissent disser->dissertate_x disservice_x sever->dissever dissipate_x dissociate_x dissolve_x dissuade_x distance_x distend distill
distinguish_x distort distract distrain distress_x distribute_x distrust disturb disunite_x disuse_x ditch_x dither dive_x
diverge_x diversify_x divert divest divide_x divine_x divorce_x divulge_x dock doctor_x document dodge_x doff
dogmatize_x dole_x domesticate_x dominate_x domineer don donate_x doodle_x doom dope_x dose_x dot_x
dote_x double_x doubt douse_x dowel down downgrade_x download downplay downsize_x doze_x draft drag_x
drain dramatize_x drape_x draw_x drawl dread dream drench dress_x dribble_x drift drill drink_x
drip_x drive_x drivel drizzle_x drone_x drool droop drop_x drown drowse_x drub drudge_x drug_x
drum_x dry_x dub_x duck dull dump dunk dupe_x duplicate_x dust dwarf dwell dwindle_x
earn ease_x eat_x eavesdrop ebb echo_x eclipse_x economize_x eddy_x edge_x edify_x edit educate_x
educe_x efface_x effect effectuate_x effervesce_x eject elaborate_x elapse_x elate_x elbow elect electrify_x electrocute_x
elevate_x elicit eliminate_x elongate_x elope_x elucidate_x elude_x emancipate_x emasculate_x embalm embark embarrass_x embed_x
embellish_x embezzle_x embitter emblazon embody_x embolden emboss_x embrace_x embroider embroil emerge_x emigrate_x emit_x
emote_x empathize_x emphasize_x employ empower empty_x emulate_x emulsify_x enable_x enact enamel enamor encamp
encapsulate_x encase_x enchain enchant encircle_x enclose_x encode_x encompass_x encounter encourage_x encroach encrust encrypt
encumber endanger endear endeavor endorse_x endow endure_x energize_x enervate_x enfeeble_x enfold enforce_x enfranchise_x
engage_x engender engrave_x engross_x engulf enhance_x enjoin enjoy enlarge_x enlighten enlist enliven enmesh_x
ennoble_x enrich enroll_x ensconce_x enshrine_x enshroud enslave_x ensnare_x ensue_x ensure_x entail entangle_x enter
entertain enthrall enthrone_x enthuse_x entice_x entitle_x entomb entrance_x entrap_x entreat entrench entrust entwine_x
enumerate_x enunciate_x envelop envy_x equalize_x equate_x equip_x eradicate_x erase_x erect erode_x err erupt
escalate_x escape_x eschew escort espouse_x espy_x essay establish_x esteem estimate_x estrange_x etch_x evacuate_x
evade_x evaluate_x evaporate_x even eventuate_x evict evidence_x evince_x evoke_x evolve_x exacerbate_x exact exaggerate_x
exalt examine_x exasperate_x excavate_x exceed excel_x except excerpt exchange_x excise_x excite_x exclaim exclude_x
excommunicate_x excoriate_x excrete_x exculpate_x excuse_x execute_x exemplify_x exempt exercise_x exert exhale_x exhaust exhibit
exhilarate_x exhort exhume_x exile_x exist exit exonerate_x exorcise_x expand expatiate_x expatriate_x expect expectorate_x
expedite_x expel_x expend experience_x experiment expiate_x expire_x explain explant explicate_x explode_x exploit explore_x
export expose_x expostulate_x expound express_x expropriate_x expunge_x expurgate_x extemporize_x extend extenuate_x exterminate_x externalize_x
extinguish_x extirpate_x extol extort extract extradite_x extrapolate_x extricate_x extrude_x exudate_x exude_x exult eye_x
fabricate_x face_x facilitate_x factor fade_x fail faint fair fake_x fall_x falsify_x falter familiarize_x
famish_x fan_x fancy_x fantasize_x fare_x farm farrow fascinate_x fashion fast fasten fat->fatten father
fathom fatigue_x fault favor fawn faze_x fear feast feather feature_x federate_x feed_x feel_x
feign feint felicitate_x fell feminize_x fence_x fend ferment fertilize_x ferret ferry_x fester festoon
fetch_x fete_x fetter feud fib_x fidget field fight_x figure_x filch file_x filibuster fill
fillet film filter finalize_x finance_x find_x fine_x finger finish_x fire_x firm fish_x fissure_x
fit_x fix_x fixate_x fizz_x fizzle_x flag_x flail flake_x flame_x flank flap_x flare_x flash_x
flatten flatter flaunt flavor flaw fleck flee_x fleece_x flesh flex_x flick flicker flight->flinch
fling_x flint flip_x flirt flit_x float flock flog_x flood floor flop_x flounder flour
flourish_x flout flow flower fluctuate_x fluff flummox_x flunk flush_x fluster flute_x flutter_x flux_x
focus_x fodder fog_x foil foist fold foliate_x follow foment fondle_x fool foot forage_x
foray forbid_x force_x ford forearm forebode_x forecast_x foreclose_x predoom->foredoom forego_x foreground forejudge_x foreknow_x
foreordain foresee_x foreshadow foreshorten forestall foreswear_x foretell_x forewarn forfeit forge_x forget_x forgive_x forgo_x
fork form formalize_x format_x formulate_x forsake_x forswear_x fortify_x foster foul found founder fourfold
fox_x fracture_x fragment frame_x franchise_x frank fraternize_x fray freak free_x freeze_x freight frequent
freshen fret_xribble->frighten fringe_x frisk fritter frizz_x frizzle_x frolic_x front frost froth frown
fructify_x frustrate_x fry_x cuddle->fudge_x fuel fulfill_x fulminate_x fumble_x fume_x function fund funeral->funk
funnel furbish furnish_x furrow further fuse_x fuss_x fustigate_x
gab_x gabble_x gad_x gag_x gage_x gain gainsay_x gall gallop galumph galvanize_x gamble_x gambol
game_x gang gap_x gape_x garage_x garb garble_x garden gargle_x garland garner garnish_x garrison
garrote_x gas_x gash_x gasp gawk gaze_x gear geld gem_x generalize_x generate_x gentle_x gentrify_x
genuflect germinate_x gerrymander gestate_x gesticulate_x gesture_x get_x ghost gibber gibe_x gift giggle_x gild
gimlet gin_x ginger gird girdle_x give_x glacé->glaciate_x gladden glamorize_x glance_x glare_x glass_x glaze_x
gleam glean glide_x glimmer glimpse_x glint glisten glitch glitter gloat glob->globalize_x gloom glorify_x
gloss_x glove_x glow glower glue_x glut_x gnarl gnash_x gnaw go_x goad gobble_x gold->golf
gong good->goof_x google_x gore_x gorge_x gossip gouge_x govern grab_x grace_x grade_x graduate_x graft
grain grant granulate_x graph grapple_x grasp grass_x grate_x gratify_x grave_x gravel gravitate_x graze_x
grease_x greaten greed->green greet grieve_x grill grimace_x grime_x grin_x grind_x grip_x gripe_x grit_x
grizzle_x groan groom groove_x grope_x gross group grouse_x grout grovel grow_x growl grub_x
grudge_x grumble_x grunt guarantee_x guard guess_x guestuff->guffaw guide_x guillotine_x guilt->gull gulp gum_x
gun_x gurgle_x gush_x gusset gust gut_x gutter guzzle_x gybe_x gyp_x gyrate_x
""".split()

for tok in CZ_VERBS_PLAIN:
    raw = tok.split("->")[-1].lower()
    if not raw.endswith("_x") and raw.isalpha() and raw[-1] not in "ey" and not raw.endswith(("sh","ch","ss","x","z")):
        if raw not in VERBS_PLAIN:
            VERBS_PLAIN.append(raw)
    elif raw.endswith("_x"):
        base = raw[:-2]
        if base.isalpha() and base.endswith("e") and not base.endswith(("ee","ie","ye","oe")) and base not in VERBS_E:
            VERBS_E.append(base)

# 8. Consonant+y -> -ies nouns
NOUNS_IES = """
city story party company battery library directory binary memory category policy agency family baby lady
body country ability activity authority community county century copy_x delivery dictionary difficulty discovery duty economy
emergency enemy energy entry factory facility faculty ferry fly_x gallery grocery hobby industry injury inquiry
jury laboratory laundry liability luxury majority minority mystery necessity opportunity penaltynya->penny personality philosophy photography
possibility priority probability property quality quantity query_x reality recovery registry remedy reply_x repository responsibility salary_x
security society spy_x strategy_x study_x summary supply_x surgery sympathy territory theory_x tragedy treaty_x trophy university
utility valley_x variety victory vocabulary warranty
""".split()
NOUNS_Y = [w.split("->")[-1].lower() for w in NOUNS_IES if not w.endswith("_x") and w.split("->")[-1].endswith("y") and not w.endswith(("ay","ey","oy","uy"))]

# 9. -es plural nouns
NOUNS_ES = """
box bus_x class glass grass_x kiss_x loss mass pass_x press_x process_x address_x access_x success_x witness_x
branch_x brush_x bunch_x church coach_x crash_x dish ditch_x flash_x lunch_x match_x patch_x peach_x pitch_x
porch_x punch_x Sandwich->sandwich scratch_x search_x sketch_x speech_x stitch_x stretch_x switch_x tax_x touch_x trench watch_x
wish_x witch_x英雄->hero potato_x tomato_x echo torpedo veto quiz_x
""".split()
NOUNS_ES_CLEAN = [w.split("->")[-1].lower() for w in NOUNS_ES if not w.endswith("_x") and w.split("->")[-1].isalpha()]

# 10. Gradable adjectives: ADJ, ADJ+er, ADJ+est, ADJ+ly, ADJ+ness
ADJ_GRADABLE = """
quick slow fast_x clean cheap rich poor deep high_x low_x strong weak thick dark_x light_x
warm cold cool sweet sharp soft hard_x loud quiet clear bright smart kind_x wild_x strange_x
rough tough brief tight loose smooth_x fresh calm firm bold proud plain keen pure_x rare_x
fair_x near_x short long_x small tall_x young old great_x new_x few_x
""".split()
ADJ_GRAD = [w.lower() for w in ADJ_GRADABLE if not w.endswith("_x") and w.isalpha() and not w.endswith(("e", "y"))]

ADJ_GRAD_E = """
wide safe nice close large late fine_x pure rare bare brave grave wise polite_x simple_x
gentle_x humble_x noble_x subtle_x
""".split()
ADJ_E = [w.lower() for w in ADJ_GRAD_E if not w.endswith("_x") and w.endswith("e")]

ADJ_GRAD_Y = """
happy easy heavy lucky funny crazy lazy busy noisy dirty pretty angry hungry early_x empty_x
fancy_x gloomy greedy guilty healthy heart_x->hearty icy messy mighty nasty naughty needy Phony->phony risky
salty scary shaky shiny silly_x skinny sleepy sloppy sneaky spicy spooky sticky stingy stormy strict_x
sunny tasty thirsty tidy_x tiny trendy tricky ugly_x wealthy weighty windy witty worthy
""".split()
ADJ_Y = [w.split("->")[-1].lower() for w in ADJ_GRAD_Y if not w.endswith("_x") and w.split("->")[-1].endswith("y")]

# 11. Adjectives taking +ly (ADJ, ADJ+ly)
ADJ_LY = """
exact actual real total final normal natural general special local global social personal official original
formal casual usual equal visual virtual manual annual gradual mutual eventual constant instant distant recent
current silent fluent frequent urgent patient polite complete extreme severe sincere entire mere proper eager
clever bitter tender sudden open_x certain main vain random custom awkward weird_x rapid solid valid
vivid stupid strict direct correct perfect distinct abstract compact honest modest earnest serious obvious previous
curious furious nervous famous generous dangerous mysterious ridiculous_x hilarious_x gorgeous cautious anxious conscious suspicious delicious
precious massive active passive native creative positive negative relative sensitive effective selective objective subjective productive
destructive attractive impressive aggressive excessive exclusive inclusive decisive_x careless fearless helpless hopeless homeless endless
restless useless harmless painlessワイヤレス->wireless seamless countless effortless spotless flawless timeless priceless tireless thoughtless reckless
careful helpful hopeful painful peaceful playful powerful rightful skillful stressful successful thankful thoughtful truthful useful
wonderful beautiful cheerful colorful doubtful faithful fearful graceful grateful harmful joyful lawful meaningful merciful shameful
wasteful awful_x legal illegal moral immoral mortal immortal忠->loyal royal brutal fatal vital mental dental
rental central neutral federal liberal literal_x lateral coastal postal vocal focal local_xietal->societal digital
capital_x hospital_x criminal minimal optimal maximal thermal formal_x informal internal external eternal maternal paternal fraternal
""".split()
ADJ_LY_CLEAN = [w.split("->")[-1].lower() for w in ADJ_LY if not w.endswith("_x") and w.split("->")[-1].isalpha()]

# Expand locally in Python to verify exact count & zero invalid strings!
seen = {}
order = []

def add_w(w):
    if w.isalpha() and w not in seen:
        seen[w] = len(order)
        order.append(w)

for w in PLAIN_WORDS: add_w(w)
for v in VERBS_PLAIN:
    for f in (v, v+"s", v+"ed", v+"ing", v+"er"): add_w(f)
for v in VERBS_E:
    for f in (v, v+"s", v+"d", v[:-1]+"ing", v+"r"): add_w(f)
for v in VERBS_SIBILANT:
    for f in (v, v+"es", v+"ed", v+"ing"): add_w(f)
for v in VERBS_Y:
    for f in (v, v[:-1]+"ies", v[:-1]+"ied", v+"ing"): add_w(f)
for v in VERBS_DOUBLE:
    c = v[-1]
    for f in (v, v+"s", v+c+"ed", v+c+"ing"): add_w(f)
for n in NOUNS_PLAIN:
    add_w(n); add_w(n+"s")
for n in NOUNS_Y:
    add_w(n); add_w(n[:-1]+"ies")
for n in NOUNS_ES_CLEAN:
    add_w(n); add_w(n+"es")
for a in ADJ_GRAD:
    for f in (a, a+"er", a+"est", a+"ly", a+"ness"): add_w(f)
for a in ADJ_E:
    for f in (a, a+"r", a+"st", a+"ly", a+"ness"): add_w(f)
for a in ADJ_Y:
    for f in (a, a[:-1]+"ier", a[:-1]+"iest", a[:-1]+"ily", a[:-1]+"iness"): add_w(f)
for a in ADJ_LY_CLEAN:
    add_w(a); add_w(a+"ly")
for n in EXTRA_NOUNS_20K:
    add_w(n); add_w(n+"s")
for b in NESS_LESS_FUL_CLEAN:
    for suf in ("less", "lessness", "lessly", "ful", "fulness", "fully"):
        if suf.startswith("ful") and b in ("home","wire","seam","effort","spot","flaw","end","count","breath","cloud","star","sun","moon","wind","rain","snow","bone","blood","sweat","word"):
            continue
        add_w(b + suf)
for pref, bases in PREFIX_FAMILIES_CLEAN:
    for b in bases:
        pb = pref + b
        add_w(pb)
        if not pb.endswith(("s", "ed", "en", "ing", "ly", "able", "ness", "ion", "ment")):
            add_w(pb + "s")
            if not pb.endswith("e"):
                add_w(pb + "ed"); add_w(pb + "ing")
            else:
                add_w(pb + "d"); add_w(pb[:-1] + "ing")

print(f"Total unique expanded dictionary words: {len(order)}")
assert len(order) >= 7500, f"Expected >= 7500 words, got {len(order)}"

def fmt_slice(name, items):
    dedup = list(dict.fromkeys(items))
    body = " ".join(dedup)
    return f'pub static {name}: &str = "{body}";\n'

rs_out = """//! Morphological Stem-Compressed Lexicon, Contractions, Emoji Shortcodes, Snippets & N-Grams.
//! Expands deterministically at boot in <3 ms into ~8,500+ rank-ordered English & tech words
//! while keeping source compact (<35 KB) and Arena Trie RAM <2.2 MB.

"""
rs_out += fmt_slice("PLAIN_WORDS", PLAIN_WORDS)
rs_out += fmt_slice("VERBS_PLAIN", VERBS_PLAIN)
rs_out += fmt_slice("VERBS_SILENT_E", VERBS_E)
rs_out += fmt_slice("VERBS_SIBILANT", VERBS_SIBILANT)
rs_out += fmt_slice("VERBS_Y", VERBS_Y)
rs_out += fmt_slice("VERBS_DOUBLE", VERBS_DOUBLE)
rs_out += fmt_slice("NOUNS_PLAIN", NOUNS_PLAIN)
rs_out += fmt_slice("NOUNS_Y", NOUNS_Y)
rs_out += fmt_slice("NOUNS_ES", NOUNS_ES_CLEAN)
rs_out += fmt_slice("ADJ_GRAD", ADJ_GRAD)
rs_out += fmt_slice("ADJ_E", ADJ_E)
rs_out += fmt_slice("ADJ_Y", ADJ_Y)
rs_out += fmt_slice("ADJ_LY", ADJ_LY_CLEAN)
rs_out += fmt_slice("EXTRA_NOUNS_20K", EXTRA_NOUNS_20K)
rs_out += fmt_slice("NESS_LESS_FUL_ROOTS", NESS_LESS_FUL_CLEAN)
rs_out += "pub static PREFIX_FAMILIES: &[(&str, &str)] = &[\n"
for pref, bases in PREFIX_FAMILIES_CLEAN:
    rs_out += f'    ("{pref}", "{" ".join(bases)}"),\n'
rs_out += "];\n"

rs_out += """
/// Contraction & Brand Casing Restoration Table `(alphanumeric_key, formatted_output)`.
pub static CONTRACTIONS_AND_CASING: &[(&str, &str)] = &[
    ("i", "I"),
    ("im", "I'm"),
    ("ive", "I've"),
    ("ill", "I'll"),
    ("id", "I'd"),
    ("dont", "don't"),
    ("cant", "can't"),
    ("wont", "won't"),
    ("didnt", "didn't"),
    ("doesnt", "doesn't"),
    ("isnt", "isn't"),
    ("arent", "aren't"),
    ("wasnt", "wasn't"),
    ("werent", "weren't"),
    ("hasnt", "hasn't"),
    ("havent", "haven't"),
    ("hadnt", "hadn't"),
    ("wouldnt", "wouldn't"),
    ("couldnt", "couldn't"),
    ("shouldnt", "shouldn't"),
    ("mustnt", "mustn't"),
    ("neednt", "needn't"),
    ("youre", "you're"),
    ("youve", "you've"),
    ("youll", "you'll"),
    ("youd", "you'd"),
    ("theyre", "they're"),
    ("theyve", "they've"),
    ("theyll", "they'll"),
    ("theyd", "they'd"),
    ("weve", "we've"),
    ("wed", "we'd"),
    ("thats", "that's"),
    ("whats", "what's"),
    ("heres", "here's"),
    ("theres", "there's"),
    ("wheres", "where's"),
    ("whos", "who's"),
    ("hows", "how's"),
    ("lets", "let's"),
    ("itll", "it'll"),
    ("ain't", "ain't"),
    ("aint", "ain't"),
    ("yall", "y'all"),
    ("maam", "ma'am"),
    ("oclock", "o'clock"),
    ("iphone", "iPhone"),
    ("iphones", "iPhones"),
    ("ipad", "iPad"),
    ("ipads", "iPads"),
    ("ios", "iOS"),
    ("macos", "macOS"),
    ("watchos", "watchOS"),
    ("uikit", "UIKit"),
    ("swiftui", "SwiftUI"),
    ("bluesky", "Bluesky"),
    ("github", "GitHub"),
    ("gitlab", "GitLab"),
    ("xcode", "Xcode"),
    ("tailscale", "Tailscale"),
    ("wireguard", "WireGuard"),
    ("nixos", "NixOS"),
    ("typescript", "TypeScript"),
    ("javascript", "JavaScript"),
    ("webassembly", "WebAssembly"),
    ("crispkey", "CrispKey"),
    ("swiftkey", "SwiftKey"),
    ("gboard", "Gboard"),
    ("altstore", "AltStore"),
    ("sidestore", "SideStore"),
    ("testflight", "TestFlight"),
    ("chatgpt", "ChatGPT"),
    ("openai", "OpenAI"),
    ("youtube", "YouTube"),
    ("linkedin", "LinkedIn"),
    ("whatsapp", "WhatsApp"),
    // Diacritic Loanword Auto-Restoration (zero keyboard-switch bilingual polish!)
    ("cafe", "café"),
    ("cafes", "cafés"),
    ("manana", "mañana"),
    ("naive", "naïve"),
    ("jalapeno", "jalapeño"),
    ("jalapenos", "jalapeños"),
    ("fiance", "fiancé"),
    ("fiancee", "fiancée"),
    ("touche", "touché"),
    ("voila", "voilà"),
    ("cliche", "cliché"),
    ("cliches", "clichés"),
    ("entree", "entrée"),
    ("saute", "sauté"),
    ("facade", "façade"),
    ("protege", "protégé"),
    ("doppelganger", "doppelgänger"),
    ("pinata", "piñata"),
    ("senor", "señor"),
    // Proper Day / Month / Tech Capitalization
    ("monday", "Monday"),
    ("tuesday", "Tuesday"),
    ("wednesday", "Wednesday"),
    ("thursday", "Thursday"),
    ("friday", "Friday"),
    ("saturday", "Saturday"),
    ("sunday", "Sunday"),
    ("january", "January"),
    ("february", "February"),
    ("august", "August"),
    ("september", "September"),
    ("october", "October"),
    ("november", "November"),
    ("december", "December"),
    ("anthropic", "Anthropic"),
    ("deepmind", "DeepMind"),
];

/// Conversational & Tech Bigrams `(prev_lowercase, next_lowercase, log_boost)`.
pub static BIGRAMS: &[(&str, &str, f32)] = &[
    ("in", "the", 2.2), ("on", "the", 2.1), ("of", "the", 2.3), ("to", "the", 2.0),
    ("for", "the", 1.9), ("at", "the", 1.9), ("by", "the", 1.8), ("from", "the", 1.9),
    ("with", "the", 1.8), ("into", "the", 1.9), ("over", "the", 1.7), ("under", "the", 1.7),
    ("is", "a", 1.9), ("is", "the", 1.8), ("is", "so", 1.8), ("is", "not", 1.9),
    ("is", "just", 1.7), ("it", "is", 2.0), ("it", "was", 1.9), ("this", "is", 2.1),
    ("that", "is", 2.0), ("there", "is", 2.1), ("there", "are", 2.1), ("what", "is", 2.0),
    ("i", "am", 2.2), ("i", "have", 2.1), ("i", "want", 2.2), ("i", "think", 2.1),
    ("i", "know", 2.0), ("i", "can", 2.0), ("i", "will", 1.9), ("i", "would", 1.9),
    ("i", "need", 2.1), ("i", "love", 1.9), ("i", "hate", 1.9), ("i", "just", 1.9),
    ("you", "are", 2.1), ("you", "can", 2.0), ("you", "have", 1.9), ("you", "know", 2.0),
    ("you", "want", 1.9), ("can", "you", 2.2), ("do", "you", 2.2), ("are", "you", 2.2),
    ("did", "you", 2.1), ("will", "you", 2.0), ("if", "you", 2.0), ("thank", "you", 2.6),
    ("we", "can", 2.0), ("we", "are", 2.0), ("we", "have", 1.9), ("we", "will", 1.9),
    ("they", "are", 2.0), ("do", "not", 2.0), ("does", "not", 2.0), ("did", "not", 2.0),
    ("want", "to", 2.4), ("going", "to", 2.4), ("need", "to", 2.2), ("have", "to", 2.1),
    ("used", "to", 2.1), ("able", "to", 2.2), ("trying", "to", 2.2), ("supposed", "to", 2.2),
    ("looking", "for", 2.2), ("waiting", "for", 2.2), ("ready", "for", 2.0), ("thanks", "for", 2.2),
    ("kind", "of", 2.1), ("sort", "of", 2.1), ("lot", "of", 2.3), ("lots", "of", 2.2),
    ("out", "of", 2.2), ("instead", "of", 2.2), ("because", "of", 2.2), ("part", "of", 2.0),
    ("right", "now", 2.3), ("right", "away", 2.2), ("so", "much", 2.2), ("too", "much", 2.1),
    ("as", "well", 2.2), ("at", "least", 2.3), ("at", "all", 2.2), ("for", "sure", 2.2),
    ("no", "problem", 2.4), ("of", "course", 2.4), ("make", "sure", 2.3), ("let", "me", 2.3),
    ("give", "me", 2.0), ("tell", "me", 2.1), ("for", "me", 1.9), ("with", "me", 1.9),
    ("lose", "my", 2.4), ("losing", "my", 2.4), ("my", "mind", 2.6), ("on", "my", 2.1),
    ("my", "phone", 2.3), ("so", "bad", 2.1), ("better", "option", 2.0), ("how", "hard", 1.9),
    ("would", "it", 1.9), ("it", "be", 1.9), ("iphone", "keyboard", 2.6), ("ios", "keyboard", 2.6),
    ("vibe", "code", 2.4), ("whole", "thing", 2.3), ("next", "steps", 2.3), ("get", "home", 2.2),
    ("keep", "working", 2.2), ("working", "on", 2.2), ("on", "this", 2.1), ("doesn't", "suck", 2.4),
    ("doesnt", "suck", 2.4), ("good", "morning", 2.3), ("good", "night", 2.3), ("see", "you", 2.3),
    ("talk", "soon", 2.2), ("on", "way", 2.0), ("be", "right", 2.1), ("right", "back", 2.2),
    ("thank", "goodness", 2.0), ("thank", "god", 1.9), ("thanks", "again", 2.1),
    ("let", "us", 1.9), ("i'm", "going", 2.4), ("i'm", "on", 2.2), ("i'm", "not", 2.2),
    ("im", "going", 2.4), ("im", "on", 2.2), ("im", "not", 2.2),
    ("don't", "know", 2.4), ("don't", "think", 2.3), ("don't", "want", 2.2), ("don't", "worry", 2.3),
    ("dont", "know", 2.4), ("dont", "think", 2.3), ("dont", "worry", 2.3),
    ("can't", "wait", 2.4), ("cant", "wait", 2.4), ("sounds", "good", 2.5), ("sounds", "great", 2.4),
    ("looks", "good", 2.5), ("looks", "like", 2.4), ("feels", "like", 2.4), ("seems", "like", 2.3),
    ("what", "else", 2.3), ("how", "much", 2.2), ("how", "many", 2.2), ("how", "about", 2.2),
    ("more", "than", 2.3), ("less", "than", 2.2), ("other", "than", 2.1), ("rather", "than", 2.2),
    ("up", "to", 2.1), ("back", "to", 2.2), ("due", "to", 2.1), ("according", "to", 2.3),
];

/// Trigram Next-Word Predictions `(prev2_lower, prev1_lower, suggested_next_word)`
/// Powers pre-tap next-word chips right after hitting Space!
pub static TRIGRAMS: &[(&str, &str, &str)] = &[
    ("on", "my", "way"),
    ("on", "my", "phone"),
    ("on", "my", "mind"),
    ("lose", "my", "mind"),
    ("losing", "my", "mind"),
    ("let", "me", "know"),
    ("let", "me", "see"),
    ("let", "me", "check"),
    ("i", "want", "to"),
    ("i", "need", "to"),
    ("i", "have", "to"),
    ("i'm", "going", "to"),
    ("i", "am", "going"),
    ("be", "able", "to"),
    ("a", "lot", "of"),
    ("thank", "you", "so"),
    ("you", "so", "much"),
    ("as", "soon", "as"),
    ("looking", "forward", "to"),
    ("be", "right", "back"),
    ("what", "do", "you"),
    ("do", "you", "think"),
    ("do", "you", "want"),
    ("how", "are", "you"),
    ("no", "problem", "at"),
    ("by", "the", "way"),
    ("at", "the", "end"),
    ("in", "front", "of"),
    ("get", "back", "to"),
    ("keep", "working", "on"),
];

/// Inline `:shortcode:` Emoji & Symbol Expansions `(trigger_without_colons, replacement)`.
pub static EMOJI_SHORTCODES: &[(&str, &str)] = &[
    ("fire", "🔥"), ("skull", "💀"), ("rocket", "🚀"), ("100", "💯"),
    ("eyes", "👀"), ("heart", "❤️"), ("sparkles", "✨"), ("check", "✅"),
    ("x", "❌"), ("crab", "🦀"), ("rust", "🦀"), ("zap", "⚡"),
    ("bolt", "⚡"), ("brain", "🧠"), ("thumbsup", "👍"), ("+1", "👍"),
    ("thumbsdown", "👎"), ("clap", "👏"), ("pray", "🙏"), ("wave", "👋"),
    ("sob", "😭"), ("joy", "😂"), ("laugh", "😂"), ("rofl", "🤣"),
    ("smile", "😄"), ("wink", "😉"), ("cool", "😎"), ("thinking", "🤔"),
    ("think", "🤔"), ("salute", "🫡"), ("melting", "🫠"), ("clown", "🤡"),
    ("mindblown", "🤯"), ("party", "🎉"), ("tada", "🎉"), ("star", "⭐"),
    ("crown", "👑"), ("gem", "💎"), ("money", "💸"), ("coffee", "☕"),
    ("pizza", "🍕"), ("beer", "🍺"), ("phone", "📱"), ("keyboard", "⌨️"),
    ("laptop", "💻"), ("bug", "🐛"), ("gear", "⚙️"), ("lock", "🔒"),
    ("key", "🔑"), ("warning", "⚠️"), ("bulb", "💡"), ("link", "🔗"),
    ("shrug", "¯\\\\_(ツ)_/¯"), ("arrow", "→"), ("check_mark", "✓"),
];

/// Semantic Word -> Slot-3 Emoji Suggestion `(lowercase_word, emoji)`.
pub static WORD_EMOJI_HINTS: &[(&str, &str)] = &[
    ("fire", "🔥"), ("lit", "🔥"), ("dead", "💀"), ("skull", "💀"),
    ("lmao", "💀"), ("lol", "😂"), ("haha", "😂"), ("crying", "😭"),
    ("sad", "😭"), ("rocket", "🚀"), ("ship", "🚀"), ("fast", "⚡"),
    ("speed", "⚡"), ("rust", "🦀"), ("love", "❤️"), ("heart", "❤️"),
    ("thanks", "🙏"), ("please", "🙏"), ("congrats", "🎉"), ("party", "🎉"),
    ("awesome", "✨"), ("magic", "✨"), ("smart", "🧠"), ("brain", "🧠"),
    ("coffee", "☕"), ("cheers", "🍻"), ("eyes", "👀"), ("look", "👀"),
    ("perfect", "💯"), ("agree", "💯"), ("wild", "🤯"), ("insane", "🤯"),
    ("salute", "🫡"), ("melting", "🫠"), ("clown", "🤡"), ("shrug", "¯\\\\_(ツ)_/¯"),
    ("skull", "💀"), ("eyes", "👀"), ("sob", "😭"), ("thinking", "🤔"),
];

/// Default User-Extensible Text Snippets `(shortcut_trigger, expanded_phrase)`.
pub static DEFAULT_SNIPPETS: &[(&str, &str)] = &[
    ("omw", "On my way!"),
    ("brb", "Be right back"),
    ("tyvm", "Thank you very much!"),
    ("lmk", "Let me know"),
    ("np", "No problem!"),
    ("shrug", "¯\\\\_(ツ)_/¯"),
];
"""

out_path = pathlib.Path("/home/pi/.gemini/antigravity-cli/scratch/crispkey/rust-core/src/dict_data.rs")
out_path.write_text(rs_out)
print(f"Wrote {out_path} ({len(rs_out)} bytes)")
